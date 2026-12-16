//! Setting up a household: making an invite, joining with its code, and confirming the
//! partner's device after both screens show the same safety phrase. The household's secrets
//! are kept in this computer's encrypted database (whose key is in the system keychain), never
//! in the shared folder, backups or exports.
use crate::sync_folder::{FolderReport, SyncKeys};
use crate::App;
use chrono::NaiveDate;
use ed25519_dalek::SigningKey;
use fin_sync::pair::{
    format_code, hex, new_code, open_invite, open_join, parse_code, random_bytes, safety_phrase,
    seal_invite, seal_join, unhex, verifying_key, Invite, Join,
};
use fin_sync::{Folder, HouseholdKey};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

const SECRETS: &str = "sync.household";
/// The folder made inside the chosen cloud folder.
pub const TOP: &str = "Golden Household";
const INVITE: &str = "invite.gci";
const JOIN: &str = "join.gcj";
const INVITE_DAYS: i64 = 7;

#[derive(Debug, Clone, Serialize, Deserialize)]
struct Secrets {
    household: String,
    key: String,
    signer: String,
    /// Partner device id to its signing key (public part), hex.
    partners: BTreeMap<String, String>,
    /// The household's folder.
    folder: String,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct InviteInfo {
    /// For the other partner to type, shown once.
    pub code: String,
    pub folder: String,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Joined {
    pub phrase: String,
    pub licence_used: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PendingJoin {
    pub device: String,
    pub phrase: String,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HouseholdStatus {
    pub paired: bool,
    pub folder: Option<String>,
    pub partners: Vec<String>,
    /// Confirmed partner devices whose folder is gone (they left the household).
    pub partners_gone: Vec<String>,
    /// The phrase to compare, once a partner is confirmed.
    pub phrase: Option<String>,
    pub last: Option<LastSync>,
}

/// The latest sync, for the household screen.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LastSync {
    /// Milliseconds since the Unix epoch.
    pub at_ms: u64,
    pub sent: usize,
    pub received: usize,
    pub conflicts: usize,
    #[serde(default)]
    pub problems: Vec<String>,
    /// Set when the sync failed (such as the folder being unreachable).
    #[serde(default)]
    pub error: Option<String>,
}

fn household_key(s: &Secrets) -> Result<HouseholdKey, String> {
    let k: [u8; 32] = unhex(&s.key)
        .and_then(|v| v.try_into().ok())
        .ok_or("The household key is damaged.")?;
    Ok(HouseholdKey(k))
}

fn signer(s: &Secrets) -> Result<SigningKey, String> {
    let k: [u8; 32] = unhex(&s.signer)
        .and_then(|v| v.try_into().ok())
        .ok_or("This computer's household key is damaged.")?;
    Ok(SigningKey::from_bytes(&k))
}

impl App {
    fn secrets(&self) -> Result<Option<Secrets>, String> {
        Ok(self
            .db
            .get_setting(SECRETS)
            .map_err(|e| e.to_string())?
            .and_then(|s| serde_json::from_str(&s).ok()))
    }

    fn save_secrets(&self, s: &Secrets) -> Result<(), String> {
        self.db
            .set_setting(
                SECRETS,
                &serde_json::to_string(s).map_err(|e| e.to_string())?,
            )
            .map_err(|e| e.to_string())
    }

    /// The household folder and keys, once this computer is in a household.
    pub fn sync_keys(&self) -> Result<Option<(Folder, SyncKeys)>, String> {
        let Some(s) = self.secrets()? else {
            return Ok(None);
        };
        let mut partners = BTreeMap::new();
        for (d, k) in &s.partners {
            partners.insert(
                d.clone(),
                verifying_key(k).ok_or("A partner's key is damaged.")?,
            );
        }
        Ok(Some((
            Folder::new(&s.folder),
            SyncKeys {
                household: s.household.clone(),
                key: household_key(&s)?,
                signer: signer(&s)?,
                partners,
            },
        )))
    }

    /// Start a household in `base` (a folder the cloud service keeps in step on both
    /// computers) and make an invite for the other partner.
    pub fn sync_create_household(
        &self,
        base: &Path,
        today: NaiveDate,
    ) -> Result<InviteInfo, String> {
        self.require_edit()?;
        if self.secrets()?.is_some() {
            return Err("This computer is already in a household.".into());
        }
        let household = hex(&random_bytes::<8>());
        let key = HouseholdKey::random();
        let signer = SigningKey::from_bytes(&random_bytes::<32>());
        let me = self.sync_device_id()?;
        let root = base.join(TOP).join(&household);
        std::fs::create_dir_all(root.join("devices").join(&me))
            .map_err(|e| format!("Couldn't make the household folder: {e}"))?;
        let code = new_code();
        let invite = Invite {
            household: household.clone(),
            key: hex(&key.0),
            device: me,
            device_key: hex(&signer.verifying_key().to_bytes()),
            licence: self
                .db
                .get_setting("license_token")
                .map_err(|e| e.to_string())?,
            trial_started: self
                .db
                .get_setting("first_run")
                .map_err(|e| e.to_string())?,
            made: today.format("%Y-%m-%d").to_string(),
        };
        std::fs::write(root.join(INVITE), seal_invite(&invite, &code))
            .map_err(|e| format!("Couldn't write the invite: {e}"))?;
        self.save_secrets(&Secrets {
            household,
            key: hex(&key.0),
            signer: hex(&signer.to_bytes()),
            partners: BTreeMap::new(),
            folder: root.to_string_lossy().into_owned(),
        })?;
        self.sync_turn_on()?;
        Ok(InviteInfo {
            code: format_code(&code),
            folder: root.to_string_lossy().into_owned(),
        })
    }

    /// Make a new invite code for a household this computer is in (the old one stops working).
    pub fn sync_new_invite(&self, today: NaiveDate) -> Result<InviteInfo, String> {
        self.require_edit()?;
        let s = self
            .secrets()?
            .ok_or("This computer isn't in a household yet.")?;
        let me = self.sync_device_id()?;
        let code = new_code();
        let invite = Invite {
            household: s.household.clone(),
            key: s.key.clone(),
            device: me,
            device_key: hex(&signer(&s)?.verifying_key().to_bytes()),
            licence: self
                .db
                .get_setting("license_token")
                .map_err(|e| e.to_string())?,
            trial_started: self
                .db
                .get_setting("first_run")
                .map_err(|e| e.to_string())?,
            made: today.format("%Y-%m-%d").to_string(),
        };
        std::fs::write(
            Path::new(&s.folder).join(INVITE),
            seal_invite(&invite, &code),
        )
        .map_err(|e| format!("Couldn't write the invite: {e}"))?;
        Ok(InviteInfo {
            code: format_code(&code),
            folder: s.folder,
        })
    }

    /// Join the household whose invite, in `base`, opens with `code`.
    pub fn sync_join_household(
        &mut self,
        base: &Path,
        code: &str,
        today: NaiveDate,
    ) -> Result<Joined, String> {
        self.require_edit()?;
        if self.secrets()?.is_some() {
            return Err("This computer is already in a household.".into());
        }
        let code = parse_code(code)
            .map_err(|_| "That code isn't right: it has 26 letters and numbers.".to_string())?;
        let (root, invite) = find_invite(base, &code)?;
        let made = NaiveDate::parse_from_str(&invite.made, "%Y-%m-%d")
            .map_err(|_| "The invite is damaged.")?;
        if (today - made).num_days() > INVITE_DAYS {
            return Err("This invite has expired. Ask your partner for a new code.".into());
        }
        let key: [u8; 32] = unhex(&invite.key)
            .and_then(|v| v.try_into().ok())
            .ok_or("The invite is damaged.")?;
        let key = HouseholdKey(key);
        let partner_key = verifying_key(&invite.device_key).ok_or("The invite is damaged.")?;
        let signer = SigningKey::from_bytes(&random_bytes::<32>());
        let me = self.sync_device_id()?;
        if me == invite.device {
            return Err("That invite was made on this computer.".into());
        }
        let folder = Folder::new(&root);
        let join = Join {
            household: invite.household.clone(),
            device: me.clone(),
            device_key: hex(&signer.verifying_key().to_bytes()),
        };
        folder
            .write_named(&me, JOIN, &seal_join(&join, &key, &signer))
            .map_err(|e| format!("Couldn't write to the household folder: {e}"))?;

        // One licence covers the couple, and pairing never restarts the trial.
        let mut licence_used = false;
        if self
            .db
            .get_setting("license_token")
            .map_err(|e| e.to_string())?
            .is_none()
        {
            if let Some(token) = &invite.licence {
                licence_used = self.activate_license(token, today).is_ok();
            }
        }
        if let Some(theirs) = invite
            .trial_started
            .as_deref()
            .and_then(|d| NaiveDate::parse_from_str(d, "%Y-%m-%d").ok())
        {
            let mine = self
                .db
                .get_setting("first_run")
                .map_err(|e| e.to_string())?
                .and_then(|d| NaiveDate::parse_from_str(&d, "%Y-%m-%d").ok());
            if mine.is_none_or(|m| theirs < m) {
                self.db
                    .set_setting("first_run", &theirs.format("%Y-%m-%d").to_string())
                    .map_err(|e| e.to_string())?;
            }
        }

        let phrase = safety_phrase(
            &invite.household,
            &key,
            &[
                (invite.device.as_str(), &partner_key),
                (me.as_str(), &signer.verifying_key()),
            ],
        );
        self.save_secrets(&Secrets {
            household: invite.household,
            key: invite.key,
            signer: hex(&signer.to_bytes()),
            partners: BTreeMap::from([(invite.device, invite.device_key)]),
            folder: root.to_string_lossy().into_owned(),
        })?;
        self.sync_turn_on()?;
        Ok(Joined {
            phrase,
            licence_used,
        })
    }

    /// Partner devices that answered the invite and wait to be confirmed.
    pub fn sync_pending_joins(&self) -> Result<Vec<PendingJoin>, String> {
        let Some(s) = self.secrets()? else {
            return Ok(vec![]);
        };
        let key = household_key(&s)?;
        let mine = signer(&s)?.verifying_key();
        let me = self.sync_device_id()?;
        let folder = Folder::new(&s.folder);
        let mut out = vec![];
        for d in folder.devices().map_err(|e| e.to_string())? {
            if d == me || s.partners.contains_key(&d) {
                continue;
            }
            let Ok(bytes) = folder.read_named(&d, JOIN) else {
                continue;
            };
            let Ok((join, vk)) = open_join(&bytes, &s.household, &key) else {
                continue;
            };
            if join.device != d {
                continue;
            }
            out.push(PendingJoin {
                phrase: safety_phrase(
                    &s.household,
                    &key,
                    &[(me.as_str(), &mine), (d.as_str(), &vk)],
                ),
                device: d,
            });
        }
        Ok(out)
    }

    /// Confirm a partner device once both screens show the same phrase. The invite is removed.
    pub fn sync_accept_join(&self, device: &str) -> Result<(), String> {
        self.require_edit()?;
        let mut s = self
            .secrets()?
            .ok_or("This computer isn't in a household yet.")?;
        let key = household_key(&s)?;
        let folder = Folder::new(&s.folder);
        let bytes = folder
            .read_named(device, JOIN)
            .map_err(|_| "That device hasn't answered the invite.".to_string())?;
        let (join, vk) = open_join(&bytes, &s.household, &key)
            .map_err(|_| "That answer is damaged.".to_string())?;
        if join.device != device {
            return Err("That answer is damaged.".into());
        }
        s.partners.insert(device.to_string(), hex(&vk.to_bytes()));
        self.save_secrets(&s)?;
        let _ = std::fs::remove_file(Path::new(&s.folder).join(INVITE));
        Ok(())
    }

    pub fn sync_household_status(&self) -> Result<HouseholdStatus, String> {
        let Some(s) = self.secrets()? else {
            return Ok(HouseholdStatus {
                paired: false,
                folder: None,
                partners: vec![],
                partners_gone: vec![],
                phrase: None,
                last: None,
            });
        };
        let key = household_key(&s)?;
        let me = self.sync_device_id()?;
        let mine = signer(&s)?.verifying_key();
        let mut devices = vec![(me.clone(), mine)];
        for (d, k) in &s.partners {
            devices.push((
                d.clone(),
                verifying_key(k).ok_or("A partner's key is damaged.")?,
            ));
        }
        let refs: Vec<(&str, &ed25519_dalek::VerifyingKey)> =
            devices.iter().map(|(d, k)| (d.as_str(), k)).collect();
        Ok(HouseholdStatus {
            paired: !s.partners.is_empty(),
            folder: Some(s.folder.clone()),
            partners: s.partners.keys().cloned().collect(),
            partners_gone: s
                .partners
                .keys()
                .filter(|d| !Path::new(&s.folder).join("devices").join(d).is_dir())
                .cloned()
                .collect(),
            phrase: (!s.partners.is_empty()).then(|| safety_phrase(&s.household, &key, &refs)),
            last: self
                .db
                .get_setting("sync.last")
                .map_err(|e| e.to_string())?
                .and_then(|j| serde_json::from_str(&j).ok()),
        })
    }

    /// Leave the household: this computer stops sharing, forgets the household's keys and
    /// removes its own files from the shared folder. Everything here stays here, and what the
    /// partner already has stays with them.
    pub fn sync_leave_household(&self) -> Result<(), String> {
        let secrets = self.secrets()?;
        let me = self.sync_device_id()?;
        self.db.sync_reset().map_err(|e| e.to_string())?;
        if let Some(s) = secrets {
            let mine = Path::new(&s.folder).join("devices").join(&me);
            if fin_sync::folder::valid_device(&me) && mine.is_dir() {
                std::fs::remove_dir_all(&mine)
                    .map_err(|e| format!("Left the household, but couldn't remove this computer's files from the folder: {e}"))?;
            }
        }
        Ok(())
    }

    /// Stop sharing with a partner device (one that left, or was lost) and change the household
    /// key, so it can't read anything written from now on. This computer's older files are
    /// replaced by one snapshot under the new key, ready for a new partner to join.
    pub fn sync_remove_partner(&self, device: &str) -> Result<(), String> {
        self.require_edit()?;
        let mut s = self
            .secrets()?
            .ok_or("This computer isn't in a household.")?;
        if s.partners.remove(device).is_none() {
            return Err("That device isn't in this household.".into());
        }
        let key = HouseholdKey::random();
        s.key = hex(&key.0);
        self.save_secrets(&s)?;
        let _ = std::fs::remove_file(Path::new(&s.folder).join(INVITE));
        let (folder, keys) = self
            .sync_keys()?
            .ok_or("This computer isn't in a household.")?;
        let me = self.sync_device_id()?;
        // Their answer to the old invite no longer opens anything; take it away.
        let gone = folder.root().join("devices").join(device);
        if fin_sync::folder::valid_device(device) && gone.is_dir() {
            let _ = std::fs::remove_dir_all(&gone);
        }
        self.db
            .set_setting(&format!("sync.read_by.{device}"), "")
            .map_err(|e| e.to_string())?;
        self.sync_rekey_files(&folder, &keys, &me)
    }

    /// Rewrite this computer's share of the folder under the current key: one snapshot of
    /// everything, and no older files.
    fn sync_rekey_files(&self, folder: &Folder, keys: &SyncKeys, me: &str) -> Result<(), String> {
        let on_disk = folder
            .seqs(me)
            .ok()
            .and_then(|v| v.last().copied())
            .unwrap_or(0);
        let saved: u64 = self
            .db
            .get_setting("sync.seq")
            .map_err(|e| e.to_string())?
            .and_then(|v| v.parse().ok())
            .unwrap_or(0);
        let last = on_disk.max(saved).max(1);
        self.db
            .set_setting("sync.seq", &last.to_string())
            .map_err(|e| e.to_string())?;
        self.sync_write_snapshot(folder, keys, last)?;
        folder.remove_upto(me, last).map_err(|e| e.to_string())?;
        Ok(())
    }

    /// Sync now with the household folder (does nothing before a household exists).
    pub fn sync_now(&mut self, wall_ms: u64) -> Result<Option<FolderReport>, String> {
        let Some((folder, keys)) = self.sync_keys()? else {
            return Ok(None);
        };
        self.sync_with_folder(&folder, &keys, wall_ms).map(Some)
    }
}

/// Look for an invite that opens with the code: in `base`, in its "Golden Household" folder,
/// or in any household folder inside that.
fn find_invite(base: &Path, code: &[u8; 16]) -> Result<(PathBuf, Invite), String> {
    let mut places = vec![base.to_path_buf()];
    for top in [base.to_path_buf(), base.join(TOP)] {
        if let Ok(rd) = std::fs::read_dir(&top) {
            for e in rd.flatten() {
                if e.path().is_dir() {
                    places.push(e.path());
                }
            }
        }
    }
    let mut seen_any = false;
    for p in places {
        let Ok(bytes) = std::fs::read(p.join(INVITE)) else {
            continue;
        };
        seen_any = true;
        if let Ok(inv) = open_invite(&bytes, code) {
            return Ok((p, inv));
        }
    }
    Err(if seen_any {
        "That code doesn't open the invite in this folder. Check it with your partner.".into()
    } else {
        "No invite here yet. Choose the folder your partner chose (it holds \"Golden Household\")."
            .into()
    })
}
