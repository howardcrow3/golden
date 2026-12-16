//! Sealed change files. A batch of operations is encrypted with the household key
//! (XChaCha20-Poly1305) and signed by the device that wrote it (Ed25519), so the cloud folder
//! holding the files learns nothing and a file can't be altered, swapped between devices or
//! replayed under another number without the partner's copy refusing it.
//!
//! Layout: `GCH1` | 24-byte nonce | ciphertext | 64-byte signature over everything before it.
//! The household, device and file number are bound into the cipher as associated data.
use crate::op::{Op, SCHEMA};
use chacha20poly1305::aead::{Aead, KeyInit, Payload};
use chacha20poly1305::{XChaCha20Poly1305, XNonce};
use ed25519_dalek::{Signature, Signer, SigningKey, Verifier, VerifyingKey};
use serde::{Deserialize, Serialize};

const MAGIC: &[u8; 4] = b"GCH1";
const NONCE: usize = 24;
const SIG: usize = 64;

/// The secret both partners' copies share, made at pairing.
#[derive(Clone, PartialEq, Eq)]
pub struct HouseholdKey(pub [u8; 32]);

impl std::fmt::Debug for HouseholdKey {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("HouseholdKey(..)")
    }
}

impl HouseholdKey {
    pub fn random() -> HouseholdKey {
        let mut k = [0u8; 32];
        getrandom::getrandom(&mut k).expect("system randomness");
        HouseholdKey(k)
    }
}

/// One file's contents.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Batch {
    pub schema: u32,
    pub household: String,
    pub device: String,
    pub seq: u64,
    pub ops: Vec<Op>,
    /// How far the writer had read each other device's files, so a device knows when its old
    /// files can be removed.
    #[serde(default)]
    pub read: std::collections::BTreeMap<String, u64>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SealError {
    /// Not a Golden change file, or cut short.
    NotAFile,
    /// The signature doesn't match the device's key: altered, or not written by that device.
    BadSignature,
    /// The household key doesn't open it, or it was moved to another name.
    CantOpen,
    /// Opened, but its contents are not what its name says.
    Mismatch,
}

impl std::fmt::Display for SealError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            SealError::NotAFile => "not a Golden change file",
            SealError::BadSignature => "signature doesn't match the partner's device",
            SealError::CantOpen => "can't be opened with this household's key",
            SealError::Mismatch => "contents don't match the file's name",
        })
    }
}

fn aad(household: &str, device: &str, seq: u64) -> Vec<u8> {
    format!("golden-household-sync/1|{household}|{device}|{seq}").into_bytes()
}

/// Seal a batch for the shared folder.
pub fn seal(batch: &Batch, key: &HouseholdKey, signer: &SigningKey) -> Vec<u8> {
    let mut nonce = [0u8; NONCE];
    getrandom::getrandom(&mut nonce).expect("system randomness");
    let plain = serde_json::to_vec(batch).expect("batch serializes");
    let cipher = XChaCha20Poly1305::new((&key.0).into());
    let ct = cipher
        .encrypt(
            XNonce::from_slice(&nonce),
            Payload {
                msg: &plain,
                aad: &aad(&batch.household, &batch.device, batch.seq),
            },
        )
        .expect("encryption can't fail for in-memory data");
    let mut out = Vec::with_capacity(4 + NONCE + ct.len() + SIG);
    out.extend_from_slice(MAGIC);
    out.extend_from_slice(&nonce);
    out.extend_from_slice(&ct);
    let sig = signer.sign(&out);
    out.extend_from_slice(&sig.to_bytes());
    out
}

/// Open a file named for `device` and number `seq`, written by the holder of `author`.
pub fn open(
    bytes: &[u8],
    household: &str,
    device: &str,
    seq: u64,
    key: &HouseholdKey,
    author: &VerifyingKey,
) -> Result<Batch, SealError> {
    if bytes.len() < 4 + NONCE + 16 + SIG || &bytes[..4] != MAGIC {
        return Err(SealError::NotAFile);
    }
    let (body, sig) = bytes.split_at(bytes.len() - SIG);
    let sig = Signature::from_slice(sig).map_err(|_| SealError::NotAFile)?;
    author
        .verify(body, &sig)
        .map_err(|_| SealError::BadSignature)?;
    let nonce = &body[4..4 + NONCE];
    let cipher = XChaCha20Poly1305::new((&key.0).into());
    let plain = cipher
        .decrypt(
            XNonce::from_slice(nonce),
            Payload {
                msg: &body[4 + NONCE..],
                aad: &aad(household, device, seq),
            },
        )
        .map_err(|_| SealError::CantOpen)?;
    let batch: Batch = serde_json::from_slice(&plain).map_err(|_| SealError::Mismatch)?;
    if batch.household != household || batch.device != device || batch.seq != seq {
        return Err(SealError::Mismatch);
    }
    Ok(batch)
}

/// Snapshots are sealed under a different household name, so a snapshot can't stand in for a
/// change file of the same number or the other way round.
pub fn snapshot_household(household: &str) -> String {
    format!("{household}#snapshot")
}

impl Batch {
    pub fn new(household: &str, device: &str, seq: u64, ops: Vec<Op>) -> Batch {
        Batch {
            schema: SCHEMA,
            household: household.into(),
            device: device.into(),
            seq,
            ops,
            read: Default::default(),
        }
    }
}
