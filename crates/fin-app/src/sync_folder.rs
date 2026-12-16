//! Couples sync through a shared cloud folder: this computer's changes are sealed into its next
//! numbered file, and each partner device's new files are opened, checked and merged in order.
//! A file that fails its checks stops reading that device (nothing after it is skipped past),
//! and changes that couldn't be written are kept and sent next time.
use crate::sync::SyncReport;
use crate::App;
use ed25519_dalek::{SigningKey, VerifyingKey};
use fin_sync::seal::{open, seal};
use fin_sync::{Batch, Folder, HouseholdKey, Op, SCHEMA};
use serde::Serialize;
use std::collections::BTreeMap;

/// The household's secrets on this computer (kept in the system keychain once paired).
pub struct SyncKeys {
    pub household: String,
    pub key: HouseholdKey,
    pub signer: SigningKey,
    /// Partner devices and the keys their files must be signed with.
    pub partners: BTreeMap<String, VerifyingKey>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct FolderReport {
    /// Operations written to this computer's new file.
    pub sent: usize,
    /// Partner files read and merged.
    pub files_read: usize,
    pub merge: SyncReport,
    /// Files that weren't merged, and why, in words.
    pub problems: Vec<String>,
}

fn add(into: &mut SyncReport, r: SyncReport) {
    into.applied += r.applied;
    into.ignored += r.ignored;
    into.conflicts += r.conflicts;
    into.too_new += r.too_new;
    into.waiting = r.waiting;
}

impl App {
    /// One round with the shared folder: send, then receive.
    pub fn sync_with_folder(
        &self,
        folder: &Folder,
        keys: &SyncKeys,
        wall_ms: u64,
    ) -> Result<FolderReport, String> {
        let me = self.sync_device_id()?;
        let mut report = FolderReport::default();
        let e = |e: fin_db::DbError| e.to_string();

        // Send: anything left from a failed write first, then what changed since.
        let mut ops: Vec<Op> = self
            .db
            .get_setting("sync.unsent")
            .map_err(e)?
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default();
        ops.extend(self.sync_outgoing(wall_ms)?);
        if !ops.is_empty() {
            let last: u64 = self
                .db
                .get_setting("sync.seq")
                .map_err(e)?
                .and_then(|s| s.parse().ok())
                .unwrap_or(0);
            let on_disk = folder
                .seqs(&me)
                .ok()
                .and_then(|v| v.last().copied())
                .unwrap_or(0);
            let seq = last.max(on_disk) + 1;
            let bytes = seal(
                &Batch::new(&keys.household, &me, seq, ops.clone()),
                &keys.key,
                &keys.signer,
            );
            if let Err(err) = folder.write(&me, seq, &bytes) {
                self.db
                    .set_setting(
                        "sync.unsent",
                        &serde_json::to_string(&ops).map_err(|e| e.to_string())?,
                    )
                    .map_err(e)?;
                return Err(format!("Couldn't write to the household folder: {err}"));
            }
            self.db
                .set_setting("sync.seq", &seq.to_string())
                .map_err(e)?;
            self.db.set_setting("sync.unsent", "[]").map_err(e)?;
            report.sent = ops.len();
        }

        // Receive.
        for device in folder.devices().map_err(|e| e.to_string())? {
            if device == me {
                continue;
            }
            let Some(author) = keys.partners.get(&device) else {
                report.problems.push(format!(
                    "Files from an unknown device ({device}) were left alone."
                ));
                continue;
            };
            let cursor = self.db.sync_cursor(&device).map_err(e)?;
            for seq in folder.seqs(&device).map_err(|e| e.to_string())? {
                if seq as i64 <= cursor {
                    continue;
                }
                let batch = folder
                    .read(&device, seq)
                    .map_err(|e| e.to_string())
                    .and_then(|b| {
                        open(&b, &keys.household, &device, seq, &keys.key, author)
                            .map_err(|e| e.to_string())
                    });
                let batch = match batch {
                    Ok(b) => b,
                    Err(why) => {
                        report.problems.push(format!(
                            "A partner file ({device}/{seq}) was not merged: {why}."
                        ));
                        break;
                    }
                };
                if batch.schema > SCHEMA {
                    report.merge.too_new += batch.ops.len();
                    break;
                }
                let r = self.sync_apply(&batch.ops, wall_ms)?;
                add(&mut report.merge, r);
                self.db.set_sync_cursor(&device, seq as i64).map_err(e)?;
                report.files_read += 1;
            }
        }
        Ok(report)
    }
}
