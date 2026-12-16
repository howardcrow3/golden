//! Pairing two copies of Golden into one household. The first partner makes an invite: a
//! random 128-bit code (shown once, typed by the other partner) opens a small sealed file in
//! the shared folder holding the household key. The joining copy answers with its own signing
//! key, sealed with the household key and signed. Both screens then show the same six-word
//! safety phrase, worked out from the household key and both devices' keys, so a swapped file
//! would show different words.
use chacha20poly1305::aead::{Aead, KeyInit, Payload};
use chacha20poly1305::{XChaCha20Poly1305, XNonce};
use ed25519_dalek::{Signature, Signer, SigningKey, Verifier, VerifyingKey};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::seal::HouseholdKey;

const INVITE_MAGIC: &[u8; 4] = b"GCI1";
const JOIN_MAGIC: &[u8; 4] = b"GCJ1";
const NONCE: usize = 24;
const CROCKFORD: &[u8; 32] = b"0123456789ABCDEFGHJKMNPQRSTVWXYZ";

/// What the invite file carries to the joining copy.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Invite {
    pub household: String,
    /// The household key, hex.
    pub key: String,
    pub device: String,
    /// The inviting device's signing key (public part), hex.
    pub device_key: String,
    /// One licence covers the couple: the joining copy activates with it.
    #[serde(default)]
    pub licence: Option<String>,
    /// The trial's first day, so pairing can't start a new trial.
    #[serde(default)]
    pub trial_started: Option<String>,
    /// YYYY-MM-DD; the invite works for seven days.
    pub made: String,
}

/// The joining copy's answer.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Join {
    pub household: String,
    pub device: String,
    pub device_key: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PairError {
    /// The code isn't 26 letters and digits.
    BadCode,
    /// No invite in the folder opens with this code.
    NoMatch,
    /// Opened, but the signature or contents are wrong.
    Damaged,
}

pub fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

pub fn unhex(s: &str) -> Option<Vec<u8>> {
    if !s.len().is_multiple_of(2) {
        return None;
    }
    (0..s.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(s.get(i..i + 2)?, 16).ok())
        .collect()
}

pub fn random_bytes<const N: usize>() -> [u8; N] {
    let mut b = [0u8; N];
    getrandom::getrandom(&mut b).expect("system randomness");
    b
}

/// A new invite code: 128 random bits.
pub fn new_code() -> [u8; 16] {
    random_bytes()
}

/// The code as typed: 26 characters in groups (Crockford base32, no I, L, O or U).
pub fn format_code(code: &[u8; 16]) -> String {
    let mut bits: u128 = u128::from_be_bytes(*code);
    let mut chars = [0u8; 26];
    for c in chars.iter_mut().rev() {
        *c = CROCKFORD[(bits & 31) as usize];
        bits >>= 5;
    }
    let s = String::from_utf8(chars.to_vec()).expect("ascii");
    format!(
        "{}-{}-{}-{}-{}",
        &s[0..5],
        &s[5..10],
        &s[10..15],
        &s[15..20],
        &s[20..26]
    )
}

/// Read a typed code, forgiving spaces, dashes, case and look-alike letters.
pub fn parse_code(typed: &str) -> Result<[u8; 16], PairError> {
    let mut bits: u128 = 0;
    let mut n = 0;
    for ch in typed.chars() {
        let c = match ch.to_ascii_uppercase() {
            ' ' | '-' | '\t' => continue,
            'O' => '0',
            'I' | 'L' => '1',
            c => c,
        };
        let v = CROCKFORD
            .iter()
            .position(|x| *x as char == c)
            .ok_or(PairError::BadCode)?;
        if n == 0 && v > 7 {
            // The first character carries only 3 bits.
            return Err(PairError::BadCode);
        }
        bits = (bits << 5) | v as u128;
        n += 1;
    }
    if n != 26 {
        return Err(PairError::BadCode);
    }
    Ok(bits.to_be_bytes())
}

fn invite_key(code: &[u8; 16]) -> [u8; 32] {
    let mut h = Sha256::new();
    h.update(b"golden-invite-v1|");
    h.update(code);
    h.finalize().into()
}

fn encrypt(magic: &[u8; 4], key: &[u8; 32], aad: &[u8], plain: &[u8]) -> Vec<u8> {
    let nonce: [u8; NONCE] = random_bytes();
    let ct = XChaCha20Poly1305::new(key.into())
        .encrypt(XNonce::from_slice(&nonce), Payload { msg: plain, aad })
        .expect("in-memory encryption");
    let mut out = magic.to_vec();
    out.extend_from_slice(&nonce);
    out.extend_from_slice(&ct);
    out
}

fn decrypt(magic: &[u8; 4], key: &[u8; 32], aad: &[u8], bytes: &[u8]) -> Option<Vec<u8>> {
    if bytes.len() < 4 + NONCE + 16 || &bytes[..4] != magic {
        return None;
    }
    XChaCha20Poly1305::new(key.into())
        .decrypt(
            XNonce::from_slice(&bytes[4..4 + NONCE]),
            Payload {
                msg: &bytes[4 + NONCE..],
                aad,
            },
        )
        .ok()
}

/// Seal an invite with its code.
pub fn seal_invite(invite: &Invite, code: &[u8; 16]) -> Vec<u8> {
    let plain = serde_json::to_vec(invite).expect("invite serializes");
    encrypt(INVITE_MAGIC, &invite_key(code), b"golden-invite", &plain)
}

pub fn open_invite(bytes: &[u8], code: &[u8; 16]) -> Result<Invite, PairError> {
    let plain = decrypt(INVITE_MAGIC, &invite_key(code), b"golden-invite", bytes)
        .ok_or(PairError::NoMatch)?;
    serde_json::from_slice(&plain).map_err(|_| PairError::Damaged)
}

/// Seal the joining copy's answer with the household key, signed by its new key.
pub fn seal_join(join: &Join, key: &HouseholdKey, signer: &SigningKey) -> Vec<u8> {
    let plain = serde_json::to_vec(join).expect("join serializes");
    let mut out = encrypt(JOIN_MAGIC, &key.0, join.household.as_bytes(), &plain);
    let sig = signer.sign(&out);
    out.extend_from_slice(&sig.to_bytes());
    out
}

/// Open an answer: it must be sealed with the household key and signed by the key it names.
pub fn open_join(
    bytes: &[u8],
    household: &str,
    key: &HouseholdKey,
) -> Result<(Join, VerifyingKey), PairError> {
    if bytes.len() < 64 {
        return Err(PairError::Damaged);
    }
    let (body, sig) = bytes.split_at(bytes.len() - 64);
    let plain =
        decrypt(JOIN_MAGIC, &key.0, household.as_bytes(), body).ok_or(PairError::NoMatch)?;
    let join: Join = serde_json::from_slice(&plain).map_err(|_| PairError::Damaged)?;
    let vk = verifying_key(&join.device_key).ok_or(PairError::Damaged)?;
    let sig = Signature::from_slice(sig).map_err(|_| PairError::Damaged)?;
    vk.verify(body, &sig).map_err(|_| PairError::Damaged)?;
    if join.household != household {
        return Err(PairError::Damaged);
    }
    Ok((join, vk))
}

pub fn verifying_key(hex_key: &str) -> Option<VerifyingKey> {
    let b: [u8; 32] = unhex(hex_key)?.try_into().ok()?;
    VerifyingKey::from_bytes(&b).ok()
}

/// The six words both partners compare.
pub fn safety_phrase(
    household: &str,
    key: &HouseholdKey,
    devices: &[(&str, &VerifyingKey)],
) -> String {
    let mut ds: Vec<(&str, [u8; 32])> = devices.iter().map(|(d, k)| (*d, k.to_bytes())).collect();
    ds.sort();
    let mut h = Sha256::new();
    h.update(b"golden-safety-v1|");
    h.update(household.as_bytes());
    h.update(key.0);
    for (d, k) in ds {
        h.update(d.as_bytes());
        h.update(k);
    }
    let digest = h.finalize();
    digest[..6]
        .iter()
        .map(|b| WORDS[*b as usize])
        .collect::<Vec<_>>()
        .join(" ")
}

const WORDS: [&str; 256] = [
    "acorn", "amber", "anchor", "apple", "apron", "arrow", "aspen", "atlas", "attic", "autumn",
    "bacon", "badge", "bagel", "baker", "bamboo", "banjo", "barley", "barn", "basil", "basket",
    "beacon", "beach", "bean", "bear", "beaver", "bell", "berry", "birch", "biscuit", "blanket",
    "blossom", "boat", "bonnet", "boot", "bottle", "bramble", "bread", "breeze", "brick", "bridge",
    "brook", "broom", "bubble", "bucket", "bugle", "butter", "button", "cabin", "cactus", "cake",
    "camel", "candle", "canoe", "canyon", "carrot", "castle", "cedar", "cello", "chalk", "cherry",
    "chess", "chimney", "cider", "cinnamon", "circus", "clover", "cloud", "cocoa", "comet",
    "compass", "copper", "coral", "cotton", "cougar", "cradle", "crane", "crayon", "cricket",
    "crown", "cup", "daisy", "dawn", "deer", "desert", "diamond", "dolphin", "donkey", "dove",
    "dragon", "drum", "eagle", "echo", "elbow", "elm", "ember", "falcon", "fern", "fiddle",
    "field", "fig", "flame", "flute", "forest", "fossil", "fox", "frost", "garden", "garlic",
    "gecko", "ginger", "glacier", "globe", "goose", "grape", "gravel", "harbor", "harp", "hazel",
    "heron", "hill", "honey", "hornet", "iris", "island", "ivory", "jacket", "jasmine", "jelly",
    "kayak", "kettle", "kite", "koala", "ladder", "lagoon", "lake", "lantern", "lemon", "lily",
    "lime", "linen", "lion", "lizard", "llama", "lobster", "locket", "lotus", "maple", "marble",
    "meadow", "melon", "mint", "mitten", "moon", "moss", "mountain", "muffin", "nectar", "needle",
    "nest", "nutmeg", "oak", "oasis", "ocean", "olive", "onion", "orange", "orchid", "otter",
    "owl", "paddle", "panda", "paper", "parrot", "peach", "peanut", "pearl", "pebble", "pepper",
    "piano", "pickle", "pigeon", "pillow", "pine", "planet", "plum", "pony", "poppy", "potato",
    "pumpkin", "quail", "quartz", "quilt", "rabbit", "radish", "rain", "raven", "reed", "ribbon",
    "river", "robin", "rocket", "rose", "ruby", "saddle", "sage", "salmon", "sand", "scarf",
    "seal", "shell", "silver", "sky", "sled", "slipper", "snow", "sparrow", "spider", "spoon",
    "spruce", "squash", "star", "stone", "straw", "summit", "sun", "swan", "tea", "thistle",
    "thunder", "tiger", "timber", "toast", "tomato", "topaz", "torch", "tulip", "tunnel", "turnip",
    "turtle", "umbrella", "valley", "velvet", "violet", "violin", "walnut", "walrus", "wave",
    "whale", "wheat", "willow", "window", "winter", "wolf", "wren", "yarn", "zebra",
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn codes_survive_being_typed_loosely() {
        for _ in 0..50 {
            let c = new_code();
            let shown = format_code(&c);
            assert_eq!(shown.len(), 30);
            assert_eq!(parse_code(&shown).unwrap(), c);
            assert_eq!(
                parse_code(&shown.to_lowercase().replace('-', " ")).unwrap(),
                c
            );
        }
        assert_eq!(parse_code("abc"), Err(PairError::BadCode));
        assert_eq!(
            parse_code("ZZZZZ-ZZZZZ-ZZZZZ-ZZZZZ-ZZZZZZ"),
            Err(PairError::BadCode)
        );
        let c = [0u8; 16];
        assert_eq!(parse_code("0oO00-00000-00000-00000-000000").unwrap(), c);
    }

    #[test]
    fn the_word_list_has_no_repeats() {
        let mut w = WORDS.to_vec();
        w.sort();
        w.dedup();
        assert_eq!(w.len(), 256);
    }
}
