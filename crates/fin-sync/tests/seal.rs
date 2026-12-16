use ed25519_dalek::SigningKey;
use fin_sync::seal::{open, seal};
use fin_sync::{Batch, Folder, Hlc, HouseholdKey, Op, SealError};
use serde_json::json;

fn signer(b: u8) -> SigningKey {
    SigningKey::from_bytes(&[b; 32])
}

fn batch(seq: u64) -> Batch {
    Batch::new(
        "h1",
        "aa",
        seq,
        vec![Op::set(
            "txn",
            "t1",
            "note",
            json!("hi"),
            Hlc {
                ms: 1,
                n: 0,
                dev: "aa".into(),
            },
        )],
    )
}

#[test]
fn a_sealed_file_opens_with_the_household_key_and_the_writers_signature() {
    let key = HouseholdKey::random();
    let s = signer(1);
    let bytes = seal(&batch(7), &key, &s);
    assert_eq!(
        open(&bytes, "h1", "aa", 7, &key, &s.verifying_key()).unwrap(),
        batch(7)
    );
    // Nothing readable in the file.
    assert!(!String::from_utf8_lossy(&bytes).contains("note"));
}

#[test]
fn a_wrong_key_signer_name_or_altered_byte_is_refused() {
    let key = HouseholdKey::random();
    let s = signer(1);
    let bytes = seal(&batch(7), &key, &s);
    let vk = s.verifying_key();
    assert_eq!(
        open(&bytes, "h1", "aa", 7, &HouseholdKey::random(), &vk),
        Err(SealError::CantOpen)
    );
    assert_eq!(
        open(&bytes, "h1", "aa", 7, &key, &signer(2).verifying_key()),
        Err(SealError::BadSignature)
    );
    // Renamed to another number or device: the bound name no longer matches.
    assert_eq!(
        open(&bytes, "h1", "aa", 8, &key, &vk),
        Err(SealError::CantOpen)
    );
    assert_eq!(
        open(&bytes, "h1", "bb", 7, &key, &vk),
        Err(SealError::CantOpen)
    );
    let mut bad = bytes.clone();
    bad[40] ^= 1;
    assert_eq!(
        open(&bad, "h1", "aa", 7, &key, &vk),
        Err(SealError::BadSignature)
    );
    assert_eq!(
        open(&bytes[..20], "h1", "aa", 7, &key, &vk),
        Err(SealError::NotAFile)
    );
}

#[test]
fn the_folder_keeps_each_devices_files_apart_and_in_order() {
    let dir = tempfile::tempdir().unwrap();
    let f = Folder::new(dir.path());
    f.write("aa", 2, b"two").unwrap();
    f.write("aa", 1, b"one").unwrap();
    f.write("bb", 1, b"b-one").unwrap();
    assert!(
        f.write("aa", 1, b"again").is_err(),
        "a file number is never reused"
    );
    assert!(f.write("../x", 1, b"x").is_err());
    std::fs::write(dir.path().join("devices/aa/000003 (1).gch"), b"dup").unwrap();
    assert_eq!(f.devices().unwrap(), vec!["aa", "bb"]);
    assert_eq!(f.seqs("aa").unwrap(), vec![1, 2]);
    assert_eq!(f.read("aa", 1).unwrap(), b"one");
    assert_eq!(f.remove_upto("aa", 1).unwrap(), 1);
    assert_eq!(f.seqs("aa").unwrap(), vec![2]);
}
