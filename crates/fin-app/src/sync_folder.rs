//! Couples sync through a shared cloud folder: this computer's changes are sealed into its next
//! numbered file, and each partner device's new files are opened, checked and merged in order.
//! A file that fails its checks stops reading that device (nothing after it is skipped past),
//! and changes that couldn't be written are kept and sent next time.
use crate::sync::SyncReport;
use crate::App;
use ed25519_dalek::{SigningKey, VerifyingKey};
use fin_sync::seal::{open, seal, snapshot_household};
use fin_sync::{Batch, Folder, Hlc, HouseholdKey, Op, SCHEMA};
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

/// Own change files kept before a snapshot replaces them.
pub const KEEP_FILES: usize = 50;

fn hlc(s: &str) -> Option<Hlc> {
    serde_json::from_str(s).ok()
}

fn add(into: &mut SyncReport, r: SyncReport) {
    into.applied += r.applied;
    into.ignored += r.ignored;
    into.conflicts += r.conflicts;
    into.too_new += r.too_new;
    into.waiting = r.waiting;
    for k in r.settings_changed {
        if !into.settings_changed.contains(&k) {
            into.settings_changed.push(k);
        }
    }
}

impl App {
    /// One round with the shared folder: send, then receive.
    pub fn sync_with_folder(
        &mut self,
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
            let mut batch = Batch::new(&keys.household, &me, seq, ops.clone());
            batch.read = self.sync_read_cursors(keys)?;
            let bytes = seal(&batch, &keys.key, &keys.signer);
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
            let mut cursor = self.db.sync_cursor(&device).map_err(e)?;
            let seqs = folder.seqs(&device).map_err(|e| e.to_string())?;
            let gap = seqs
                .iter()
                .copied()
                .find(|s| *s as i64 > cursor)
                .is_none_or(|first| first as i64 > cursor + 1);
            if gap {
                // Files this computer hasn't read were replaced by a snapshot: start from it.
                if let Some((snap, bytes)) =
                    folder.latest_snapshot(&device).map_err(|e| e.to_string())?
                {
                    if snap as i64 > cursor {
                        match open(
                            &bytes,
                            &snapshot_household(&keys.household),
                            &device,
                            snap,
                            &keys.key,
                            author,
                        ) {
                            Ok(b) if b.schema > SCHEMA => {
                                report.merge.too_new += b.ops.len();
                                continue;
                            }
                            Ok(b) => {
                                let r = self.sync_apply(&b.ops, wall_ms)?;
                                add(&mut report.merge, r);
                                self.note_partner_read(&device, &me, &b)?;
                                self.db.set_sync_cursor(&device, snap as i64).map_err(e)?;
                                cursor = snap as i64;
                                report.files_read += 1;
                            }
                            Err(why) => {
                                report.problems.push(format!(
                                    "A partner snapshot ({device}) was not merged: {why}."
                                ));
                                continue;
                            }
                        }
                    }
                }
            }
            for seq in seqs {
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
                self.note_partner_read(&device, &me, &batch)?;
                self.db.set_sync_cursor(&device, seq as i64).map_err(e)?;
                report.files_read += 1;
            }
        }
        self.sync_compact(folder, keys, KEEP_FILES)?;
        Ok(report)
    }

    /// Turn household sync on: capture every later edit, and send what is already here.
    pub fn sync_turn_on(&self) -> Result<usize, String> {
        self.set_sync_capture(true)?;
        self.db.sync_seed_outbox().map_err(|e| e.to_string())
    }

    fn sync_read_cursors(&self, keys: &SyncKeys) -> Result<BTreeMap<String, u64>, String> {
        let mut m = BTreeMap::new();
        for d in keys.partners.keys() {
            m.insert(
                d.clone(),
                self.db.sync_cursor(d).map_err(|e| e.to_string())?.max(0) as u64,
            );
        }
        Ok(m)
    }

    fn note_partner_read(&self, device: &str, me: &str, b: &Batch) -> Result<(), String> {
        if let Some(n) = b.read.get(me) {
            self.db
                .set_setting(&format!("sync.read_by.{device}"), &n.to_string())
                .map_err(|e| e.to_string())?;
        }
        Ok(())
    }

    /// Seal everything this computer knows into its snapshot numbered `last`.
    pub(crate) fn sync_write_snapshot(
        &self,
        folder: &Folder,
        keys: &SyncKeys,
        last: u64,
    ) -> Result<(), String> {
        let me = self.sync_device_id()?;
        let (fields, tombs) = self.db.sync_everything().map_err(|e| e.to_string())?;
        let mut ops = Vec::with_capacity(fields.len() + tombs.len());
        for (t, g, f, at, v) in fields {
            if let Some(at) = hlc(&at) {
                ops.push(Op::set(&t, &g, &f, v, at));
            }
        }
        for (t, g, at) in tombs {
            if let Some(at) = hlc(&at) {
                ops.push(Op::delete(&t, &g, at));
            }
        }
        let mut batch = Batch::new(&snapshot_household(&keys.household), &me, last, ops);
        batch.read = self.sync_read_cursors(keys)?;
        folder
            .write_snapshot(&me, last, &seal(&batch, &keys.key, &keys.signer))
            .map_err(|e| format!("Couldn't write a snapshot to the household folder: {e}"))
    }

    /// When more than `keep` own change files have built up, write a snapshot of everything
    /// this computer knows and remove the own files every partner has already read.
    pub fn sync_compact(
        &self,
        folder: &Folder,
        keys: &SyncKeys,
        keep: usize,
    ) -> Result<usize, String> {
        let me = self.sync_device_id()?;
        let e = |e: fin_db::DbError| e.to_string();
        let seqs = folder.seqs(&me).map_err(|e| e.to_string())?;
        if seqs.len() <= keep {
            return Ok(0);
        }
        let last = *seqs.last().expect("more than keep files");
        self.sync_write_snapshot(folder, keys, last)?;
        let mut upto = last;
        for d in keys.partners.keys() {
            let read: u64 = self
                .db
                .get_setting(&format!("sync.read_by.{d}"))
                .map_err(e)?
                .and_then(|s| s.parse().ok())
                .unwrap_or(0);
            upto = upto.min(read);
        }
        folder.remove_upto(&me, upto).map_err(|e| e.to_string())
    }
}
