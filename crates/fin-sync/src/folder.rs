//! The shared folder: `<root>/devices/<device>/000123.gch`. Each device writes only its own
//! folder, so the cloud service (Drive, iCloud, Dropbox) never has two writers for one file.
//! A file is written under a temporary name and renamed when complete, so a partner never reads
//! half a file. Names the cloud service adds ("conflicted copy", "(1)") are skipped.
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

pub const EXT: &str = "gch";

#[derive(Debug, Clone)]
pub struct Folder {
    root: PathBuf,
}

/// A device id is a short lowercase hex name, so it can't climb out of the folder.
pub fn valid_device(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 32
        && id
            .bytes()
            .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase())
}

fn seq_of(name: &str) -> Option<u64> {
    let stem = name.strip_suffix(&format!(".{EXT}"))?;
    if stem.len() < 6 || !stem.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    stem.parse().ok()
}

fn snap_seq(name: &str) -> Option<u64> {
    let stem = name
        .strip_prefix("snap-")?
        .strip_suffix(&format!(".{EXT}"))?;
    if stem.len() < 6 || !stem.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    stem.parse().ok()
}

pub fn snap_name(seq: u64) -> String {
    format!("snap-{seq:06}.{EXT}")
}

pub fn file_name(seq: u64) -> String {
    format!("{seq:06}.{EXT}")
}

impl Folder {
    /// `root` is the household's folder (inside "Golden Household" in the chosen cloud folder).
    pub fn new(root: impl Into<PathBuf>) -> Folder {
        Folder { root: root.into() }
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    fn device_dir(&self, device: &str) -> std::io::Result<PathBuf> {
        if !valid_device(device) {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidInput,
                "bad device id",
            ));
        }
        Ok(self.root.join("devices").join(device))
    }

    /// Write this device's file number `seq`. Refuses to replace an existing file.
    pub fn write(&self, device: &str, seq: u64, bytes: &[u8]) -> std::io::Result<PathBuf> {
        let dir = self.device_dir(device)?;
        fs::create_dir_all(&dir)?;
        let path = dir.join(file_name(seq));
        if path.exists() {
            return Err(std::io::Error::new(
                std::io::ErrorKind::AlreadyExists,
                "file number already used",
            ));
        }
        let tmp = dir.join(format!(".{}.tmp", file_name(seq)));
        {
            let mut f = fs::File::create(&tmp)?;
            f.write_all(bytes)?;
            f.sync_all()?;
        }
        fs::rename(&tmp, &path)?;
        Ok(path)
    }

    /// Every device folder present (including this device's own).
    pub fn devices(&self) -> std::io::Result<Vec<String>> {
        let dir = self.root.join("devices");
        let mut out = Vec::new();
        let Ok(rd) = fs::read_dir(&dir) else {
            return Ok(out);
        };
        for e in rd.flatten() {
            if let Some(n) = e.file_name().to_str() {
                if valid_device(n) && e.path().is_dir() {
                    out.push(n.to_string());
                }
            }
        }
        out.sort();
        Ok(out)
    }

    /// A device's file numbers, in order.
    pub fn seqs(&self, device: &str) -> std::io::Result<Vec<u64>> {
        let dir = self.device_dir(device)?;
        let mut out = Vec::new();
        let Ok(rd) = fs::read_dir(&dir) else {
            return Ok(out);
        };
        for e in rd.flatten() {
            if let Some(s) = e.file_name().to_str().and_then(seq_of) {
                out.push(s);
            }
        }
        out.sort_unstable();
        Ok(out)
    }

    pub fn read(&self, device: &str, seq: u64) -> std::io::Result<Vec<u8>> {
        fs::read(self.device_dir(device)?.join(file_name(seq)))
    }

    /// Write a small named file into this device's folder (such as its answer to an invite).
    pub fn write_named(&self, device: &str, name: &str, bytes: &[u8]) -> std::io::Result<()> {
        let dir = self.device_dir(device)?;
        fs::create_dir_all(&dir)?;
        let tmp = dir.join(format!(".{name}.tmp"));
        fs::write(&tmp, bytes)?;
        fs::rename(&tmp, dir.join(name))
    }

    pub fn read_named(&self, device: &str, name: &str) -> std::io::Result<Vec<u8>> {
        fs::read(self.device_dir(device)?.join(name))
    }

    /// Write a snapshot of everything up to this device's file `seq`, then remove older
    /// snapshots.
    pub fn write_snapshot(&self, device: &str, seq: u64, bytes: &[u8]) -> std::io::Result<()> {
        let dir = self.device_dir(device)?;
        fs::create_dir_all(&dir)?;
        let tmp = dir.join(format!(".{}.tmp", snap_name(seq)));
        {
            let mut f = fs::File::create(&tmp)?;
            f.write_all(bytes)?;
            f.sync_all()?;
        }
        fs::rename(&tmp, dir.join(snap_name(seq)))?;
        for e in fs::read_dir(&dir)?.flatten() {
            if let Some(s) = e.file_name().to_str().and_then(snap_seq) {
                if s < seq {
                    fs::remove_file(e.path())?;
                }
            }
        }
        Ok(())
    }

    /// A device's newest snapshot: its number and bytes.
    pub fn latest_snapshot(&self, device: &str) -> std::io::Result<Option<(u64, Vec<u8>)>> {
        let dir = self.device_dir(device)?;
        let Ok(rd) = fs::read_dir(&dir) else {
            return Ok(None);
        };
        let best = rd
            .flatten()
            .filter_map(|e| e.file_name().to_str().and_then(snap_seq))
            .max();
        match best {
            Some(s) => Ok(Some((s, fs::read(dir.join(snap_name(s)))?))),
            None => Ok(None),
        }
    }

    /// Remove a device's files numbered up to `upto` (after a snapshot covers them).
    pub fn remove_upto(&self, device: &str, upto: u64) -> std::io::Result<usize> {
        let mut n = 0;
        for s in self.seqs(device)? {
            if s <= upto {
                fs::remove_file(self.device_dir(device)?.join(file_name(s)))?;
                n += 1;
            }
        }
        Ok(n)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_from_the_cloud_service_are_skipped() {
        assert_eq!(seq_of("000123.gch"), Some(123));
        assert_eq!(seq_of("1234567.gch"), Some(1234567));
        assert_eq!(seq_of("000123 (1).gch"), None);
        assert_eq!(seq_of("000123 (conflicted copy).gch"), None);
        assert_eq!(seq_of(".000123.gch.tmp"), None);
        assert_eq!(seq_of("123.gch"), None);
        assert_eq!(seq_of("snap-000123.gch"), None);
        assert_eq!(snap_seq("snap-000123.gch"), Some(123));
    }

    #[test]
    fn device_ids_cannot_leave_the_folder() {
        assert!(valid_device("0a1b2c3d4e5f6a7b"));
        assert!(!valid_device("../x"));
        assert!(!valid_device("ABC"));
        assert!(!valid_device(""));
    }
}
