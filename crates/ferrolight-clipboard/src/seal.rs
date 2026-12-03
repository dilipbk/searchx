//! Sealing what is kept with the key the app supplies.
//!
//! Two keys are derived from the app's key with BLAKE3's key derivation: one
//! encrypts with XChaCha20-Poly1305, the other makes the keyed hash (the
//! fingerprint) that recognises content copied again. A sealed value is a fresh
//! random 24-byte nonce followed by the ciphertext and its tag. Its associated
//! data names which part of the store it is and the fingerprint of the entry it
//! belongs to, so no sealed value can be passed off as another.

use chacha20poly1305::aead::{Aead, Generate, KeyInit, Payload};
use chacha20poly1305::{XChaCha20Poly1305, XNonce};

const ENCRYPTION_CONTEXT: &str = "Ferrolight clipboard history 2026-12 encryption";
const FINGERPRINT_CONTEXT: &str = "Ferrolight clipboard history 2026-12 content fingerprint";

const NONCE_BYTES: usize = 24;

/// Which part of the store a sealed value is.
#[derive(Clone, Copy)]
pub(crate) enum Part {
    /// An entry's `about` part; see [`crate::encoding`].
    About,
    /// An entry's `payload` part.
    Payload,
    /// The value that tells whether the store was made with the same key.
    KeyCheck,
}

impl Part {
    fn label(self) -> &'static [u8] {
        match self {
            Part::About => b"about",
            Part::Payload => b"payload",
            Part::KeyCheck => b"key check",
        }
    }
}

/// The operating system gave no random numbers for a nonce.
#[derive(Debug)]
pub(crate) struct NoRandomness;

pub(crate) struct Keys {
    cipher: XChaCha20Poly1305,
    fingerprint: [u8; 32],
}

impl Keys {
    pub(crate) fn derive(key: &[u8; 32]) -> Self {
        let encryption = blake3::derive_key(ENCRYPTION_CONTEXT, key);
        Keys {
            cipher: XChaCha20Poly1305::new(&encryption.into()),
            fingerprint: blake3::derive_key(FINGERPRINT_CONTEXT, key),
        }
    }

    /// The keyed hash of `content`, which is the same for the same content and
    /// tells nothing about it without the key.
    pub(crate) fn fingerprint(&self, content: &[u8]) -> [u8; 32] {
        *blake3::keyed_hash(&self.fingerprint, content).as_bytes()
    }

    /// Seals `plain` as `part` of the entry with fingerprint `bound_to`.
    pub(crate) fn seal(
        &self,
        part: Part,
        bound_to: &[u8],
        plain: &[u8],
    ) -> Result<Vec<u8>, NoRandomness> {
        let nonce = XNonce::try_generate().map_err(|_| NoRandomness)?;
        let aad = associated_data(part, bound_to);
        let ciphertext = self
            .cipher
            .encrypt(
                &nonce,
                Payload {
                    msg: plain,
                    aad: &aad,
                },
            )
            .expect("XChaCha20-Poly1305 encrypts any message that fits in memory");
        let mut sealed = Vec::with_capacity(NONCE_BYTES + ciphertext.len());
        sealed.extend_from_slice(&nonce);
        sealed.extend_from_slice(&ciphertext);
        Ok(sealed)
    }

    /// The plain value sealed as `part` of the entry with fingerprint `bound_to`,
    /// or `None` if it was sealed with another key, as another part, or changed.
    pub(crate) fn open(&self, part: Part, bound_to: &[u8], sealed: &[u8]) -> Option<Vec<u8>> {
        if sealed.len() < NONCE_BYTES {
            return None;
        }
        let (nonce, ciphertext) = sealed.split_at(NONCE_BYTES);
        let nonce = XNonce::try_from(nonce).ok()?;
        let aad = associated_data(part, bound_to);
        self.cipher
            .decrypt(
                &nonce,
                Payload {
                    msg: ciphertext,
                    aad: &aad,
                },
            )
            .ok()
    }
}

fn associated_data(part: Part, bound_to: &[u8]) -> Vec<u8> {
    let label = part.label();
    let mut aad = Vec::with_capacity(1 + label.len() + bound_to.len());
    aad.push(u8::try_from(label.len()).expect("a label is short"));
    aad.extend_from_slice(label);
    aad.extend_from_slice(bound_to);
    aad
}
