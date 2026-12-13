//! Utility structs for secp256k1 (BIP340 Schnorr) keys.

use bech32::{primitives::decode::CheckedHrpstring, Bech32, Hrp};
use k256::schnorr::{
    signature::{Signer, Verifier},
    Error as SchnorrError, Signature, SigningKey, VerifyingKey,
};
use std::{
    fmt::{self, Debug, Display, Formatter},
    hash::{Hash, Hasher},
    str::FromStr,
};

use serde::{Deserialize, Serialize};

/// A 32-byte secp256k1 secret key scalar.
pub type SecretKey = [u8; 32];

#[derive(Clone)]
/// secp256k1 keypair to sign dns [Packet](crate::SignedPacket)s with BIP340
/// Schnorr signatures.
pub struct Keypair(pub(crate) SigningKey);

impl PartialEq for Keypair {
    fn eq(&self, other: &Self) -> bool {
        self.public_key() == other.public_key()
    }
}

impl Eq for Keypair {}

impl Keypair {
    /// Generates a new random `Keypair` using the operating system's CSPRNG.
    pub fn random() -> Keypair {
        loop {
            let mut bytes = [0u8; 32];

            getrandom::fill(&mut bytes).expect("getrandom failed");

            // Reject scalars outside `[1, n)`. The probability is negligible,
            // but a retry keeps the constructor infallible.
            if let Ok(signing_key) = SigningKey::from_slice(&bytes) {
                return Keypair(signing_key);
            }
        }
    }

    /// Creates a `Keypair` from a given [SecretKey].
    pub fn from_secret_key(secret_key: &SecretKey) -> Result<Keypair, SecretKeyError> {
        SigningKey::from_slice(secret_key)
            .map(Keypair)
            .map_err(|_| SecretKeyError::InvalidSecretKey)
    }

    /// Signs a message with the private key of this `Keypair`.
    pub fn sign(&self, message: &[u8]) -> Signature {
        self.0.sign(message)
    }

    /// Verifies a message against a given signature using this `Keypair`.
    pub fn verify(&self, message: &[u8], signature: &Signature) -> Result<(), SchnorrError> {
        self.0.verifying_key().verify(message, signature)
    }

    /// Returns the secret part of this `Keypair`.
    pub fn secret_key(&self) -> SecretKey {
        self.0.to_bytes().into()
    }

    /// Returns the [PublicKey] of this `Keypair`.
    pub fn public_key(&self) -> PublicKey {
        PublicKey::from(*self.0.verifying_key())
    }

    /// Converts the public key of this `Keypair` to a z-base32 encoded string.
    pub fn to_z32(&self) -> String {
        self.public_key().to_z32()
    }

    /// Converts the public key of this `Keypair` to a URI string.
    pub fn to_uri_string(&self) -> String {
        self.public_key().to_uri_string()
    }
}

// Filesystem-related operations, which are not available for WASM
#[cfg(not(wasm_browser))]
impl Keypair {
    /// Reads the [SecretKey] from a hex file and derives the `Keypair` from it.
    pub fn from_secret_key_file(
        secret_file_path: &std::path::Path,
    ) -> Result<Keypair, std::io::Error> {
        let hex_string = std::fs::read_to_string(secret_file_path)?;
        let hex_string = hex_string.trim();

        let invalid_data_err = |e: &str| std::io::Error::new(std::io::ErrorKind::InvalidData, e);

        if hex_string.len() % 2 != 0 {
            return Err(invalid_data_err("Invalid hex string length"));
        }

        let mut secret_key_bytes_vec = vec![];
        for i in (0..hex_string.len()).step_by(2) {
            let byte_str = &hex_string[i..i + 2];
            let byte = u8::from_str_radix(byte_str, 16)
                .map_err(|_| invalid_data_err("Invalid hex string"))?;
            secret_key_bytes_vec.push(byte);
        }

        let secret_key_bytes: SecretKey = secret_key_bytes_vec
            .try_into()
            .map_err(|_| invalid_data_err("Invalid secret key length"))?;

        Keypair::from_secret_key(&secret_key_bytes)
            .map_err(|_| invalid_data_err("Invalid secret key"))
    }

    /// Writes the secret of the keypair to a file, as a hex encoded string.
    /// If the file already exists, it will be overwritten.
    /// In unix like operating systems, the file permission `600` is set.
    pub fn write_secret_key_file(
        &self,
        secret_file_path: &std::path::Path,
    ) -> Result<(), std::io::Error> {
        let secret = self.secret_key();
        let hex_string: String = secret.iter().map(|b| format!("{b:02x}")).collect();
        std::fs::write(secret_file_path, hex_string)?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;

            std::fs::set_permissions(secret_file_path, std::fs::Permissions::from_mode(0o600))?;
        }
        Ok(())
    }
}

/// x-only secp256k1 public key to verify the BIP340 Schnorr signature over the
/// Nostr event that authenticates dns [Packet](crate::SignedPacket)s.
///
/// It is formatted as a NIP-19 `npub` and can also be parsed from z-base32 for
/// backward compatibility.
#[derive(Clone, Eq, PartialEq)]
pub struct PublicKey {
    pub(crate) bytes: [u8; 32],
    pub(crate) verifying_key: VerifyingKey,
}

impl Hash for PublicKey {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.bytes.hash(state);
    }
}

impl PublicKey {
    /// Format the public key as a NIP-19 `npub` string.
    pub fn to_npub(&self) -> String {
        bech32::encode::<Bech32>(
            Hrp::parse(NPUB_HRP).expect("npub is a valid human-readable part"),
            &self.bytes,
        )
        .expect("32 bytes always encode as an npub")
    }

    /// Format the public key as a z-base32 string.
    pub fn to_z32(&self) -> String {
        base32::encode(base32::Alphabet::Z, &self.bytes)
    }

    /// Format the public key as `pk:` URI string.
    pub fn to_uri_string(&self) -> String {
        format!("pk:{self}")
    }

    /// Verify a BIP340 Schnorr signature over a message.
    pub fn verify(&self, message: &[u8], signature: &Signature) -> Result<(), SchnorrError> {
        self.verifying_key.verify(message, signature)
    }

    /// Return a reference to the underlying [VerifyingKey]
    pub fn verifying_key(&self) -> &VerifyingKey {
        &self.verifying_key
    }

    /// Return the underlying [u8; 32] x-only public key bytes.
    pub fn to_bytes(&self) -> [u8; 32] {
        self.bytes
    }

    /// Return a reference to the underlying [u8; 32] x-only public key bytes.
    pub fn as_bytes(&self) -> &[u8; 32] {
        &self.bytes
    }
}

impl AsRef<Keypair> for Keypair {
    fn as_ref(&self) -> &Keypair {
        self
    }
}

impl AsRef<PublicKey> for PublicKey {
    fn as_ref(&self) -> &PublicKey {
        self
    }
}

impl TryFrom<&[u8]> for PublicKey {
    type Error = PublicKeyError;

    fn try_from(bytes: &[u8]) -> Result<Self, Self::Error> {
        if bytes.len() != 32 {
            return Err(PublicKeyError::InvalidPublicKeyLength(bytes.len()));
        }

        Ok(Self::from(
            VerifyingKey::from_slice(bytes)
                .map_err(|_| PublicKeyError::InvalidSecp256k1PublicKey)?,
        ))
    }
}

impl TryFrom<&[u8; 32]> for PublicKey {
    type Error = PublicKeyError;

    fn try_from(public: &[u8; 32]) -> Result<Self, Self::Error> {
        Self::try_from(public.as_slice())
    }
}

impl From<VerifyingKey> for PublicKey {
    fn from(verifying_key: VerifyingKey) -> Self {
        Self {
            bytes: verifying_key.to_bytes().into(),
            verifying_key,
        }
    }
}

const NPUB_HRP: &str = "npub";

/// Decode a NIP-19 `npub` string into x-only public key bytes.
fn decode_npub(s: &str) -> Option<[u8; 32]> {
    let lowered = s.to_ascii_lowercase();
    let checked = CheckedHrpstring::new::<Bech32>(&lowered).ok()?;

    if checked.hrp().as_str() != NPUB_HRP {
        return None;
    }

    checked.byte_iter().collect::<Vec<u8>>().try_into().ok()
}

/// Decode either a NIP-19 `npub` or a z-base32 public key.
fn decode_name(s: &str) -> Option<Vec<u8>> {
    if let Some(bytes) = decode_npub(s) {
        return Some(bytes.to_vec());
    }

    base32::decode(base32::Alphabet::Z, &s.to_ascii_lowercase())
}

/// Strip scheme, credentials, port, path, query, hash and subdomains from a
/// URL-ish string, leaving the final label.
fn strip_url(s: &str) -> &str {
    let mut s = s;

    s = s.split_once(':').map(|tuple| tuple.1).unwrap_or(s);
    s = s.strip_prefix("//").unwrap_or(s);
    s = s.split_once('@').map(|tuple| tuple.1).unwrap_or(s);
    s = s.split_once(':').map(|tuple| tuple.0).unwrap_or(s);
    s = s.split_once('/').map(|tuple| tuple.0).unwrap_or(s);
    s = s.split_once('?').map(|tuple| tuple.0).unwrap_or(s);
    s = s.split_once('#').map(|tuple| tuple.0).unwrap_or(s);
    s = s.trim_end_matches('.');
    s = s.rsplit_once('.').map(|tuple| tuple.1).unwrap_or(s);

    s
}

impl FromStr for PublicKey {
    type Err = PublicKeyError;

    /// Convert the TLD in a `&str` to a [PublicKey].
    ///
    /// `npub` strings are canonical, but z-base32 public keys are still
    /// accepted for backward compatibility.
    ///
    /// # Examples
    ///
    /// - `npub1wmn7kc3qjll83v39ww3qfa2tmfduxz4826kxap6pqw878wc4dffq6efkuq`
    /// - `pk:npub1wmn7kc3qjll83v39ww3qfa2tmfduxz4826kxap6pqw878wc4dffq6efkuq`
    /// - `http://npub1wmn7kc3qjll83v39ww3qfa2tmfduxz4826kxap6pqw878wc4dffq6efkuq`
    /// - `https://npub1wmn7kc3qjll83v39ww3qfa2tmfduxz4826kxap6pqw878wc4dffq6efkuq`
    /// - `https://npub1wmn7kc3qjll83v39ww3qfa2tmfduxz4826kxap6pqw878wc4dffq6efkuq/foo/bar`
    /// - `https://foo.npub1wmn7kc3qjll83v39ww3qfa2tmfduxz4826kxap6pqw878wc4dffq6efkuq.`
    /// - `https://foo.npub1wmn7kc3qjll83v39ww3qfa2tmfduxz4826kxap6pqw878wc4dffq6efkuq.#hash`
    /// - `https://foo@bar.npub1wmn7kc3qjll83v39ww3qfa2tmfduxz4826kxap6pqw878wc4dffq6efkuq.?q=v`
    /// - `https://foo@bar.npub1wmn7kc3qjll83v39ww3qfa2tmfduxz4826kxap6pqw878wc4dffq6efkuq.:8888?q=v`
    /// - `https://npub1wmn7kc3qjll83v39ww3qfa2tmfduxz4826kxap6pqw878wc4dffq6efkuq.npub1wmn7kc3qjll83v39ww3qfa2tmfduxz4826kxap6pqw878wc4dffq6efkuq`
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        let bytes = decode_name(s)
            .or_else(|| decode_name(strip_url(s)))
            .ok_or(PublicKeyError::InvalidPublicKeyEncoding)?;

        bytes.as_slice().try_into()
    }
}

impl TryFrom<&str> for PublicKey {
    type Error = PublicKeyError;

    fn try_from(s: &str) -> Result<PublicKey, PublicKeyError> {
        PublicKey::from_str(s)
    }
}

impl TryFrom<String> for PublicKey {
    type Error = PublicKeyError;

    fn try_from(s: String) -> Result<PublicKey, PublicKeyError> {
        s.as_str().try_into()
    }
}

impl TryFrom<&String> for PublicKey {
    type Error = PublicKeyError;

    fn try_from(s: &String) -> Result<PublicKey, PublicKeyError> {
        s.as_str().try_into()
    }
}

impl Display for PublicKey {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.to_npub())
    }
}

impl Display for Keypair {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.public_key())
    }
}

impl Debug for Keypair {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Keypair({})", self.public_key())
    }
}

impl Debug for PublicKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "PublicKey({self})")
    }
}

impl Serialize for PublicKey {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: serde::Serializer,
    {
        let bytes = self.to_bytes();
        bytes.serialize(serializer)
    }
}

impl<'de> Deserialize<'de> for PublicKey {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        let bytes: [u8; 32] = Deserialize::deserialize(deserializer)?;

        (&bytes).try_into().map_err(serde::de::Error::custom)
    }
}

#[derive(thiserror::Error, Debug, PartialEq, Eq)]
/// Errors while trying to create a [Keypair]
pub enum SecretKeyError {
    #[error("Invalid secp256k1 secret key; scalar must be in [1, n)")]
    /// The 32 bytes are not a valid secp256k1 scalar.
    InvalidSecretKey,
}

#[derive(thiserror::Error, Debug, PartialEq, Eq)]
/// Errors while trying to create a [PublicKey]
pub enum PublicKeyError {
    #[error("Invalid PublicKey length, expected 32 bytes but got: {0}")]
    /// Invalid PublicKey length.
    InvalidPublicKeyLength(usize),

    #[error("Invalid secp256k1 publickey; Cannot decompress x-only point")]
    /// Cannot decompress x-only secp256k1 point
    InvalidSecp256k1PublicKey,

    #[error("Invalid PublicKey encoding")]
    /// Invalid PublicKey encoding
    InvalidPublicKeyEncoding,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn npub_key() -> (Keypair, String) {
        let keypair = Keypair::random();
        let npub = keypair.public_key().to_string();
        (keypair, npub)
    }

    #[test]
    fn pakrr_key_generate() {
        let key1 = Keypair::random();
        let key2 = Keypair::from_secret_key(&key1.secret_key()).unwrap();

        assert_eq!(key1.public_key(), key2.public_key())
    }

    #[test]
    fn from_secret_key_rejects_invalid_scalars() {
        assert_eq!(
            Keypair::from_secret_key(&[0; 32]),
            Err(SecretKeyError::InvalidSecretKey)
        );
        assert_eq!(
            Keypair::from_secret_key(&[0xff; 32]),
            Err(SecretKeyError::InvalidSecretKey)
        );
    }

    #[test]
    fn npub_roundtrip() {
        let (key1, npub) = npub_key();

        assert_eq!(npub.len(), 63);
        assert!(npub.starts_with("npub1"));

        let key2 = PublicKey::from_str(&npub).unwrap();

        assert_eq!(key1.public_key(), key2)
    }

    #[test]
    fn nip19_vector() {
        // NIP-19 example: npub for the public key shown in the spec.
        let npub = "npub180cvv07tjdrrgpa0j7j7tmnyl2yr6yr7l8j4s3evf6u64th6gkwsyjh6w6";
        let bytes = [
            0x3b, 0xf0, 0xc6, 0x3f, 0xcb, 0x93, 0x46, 0x34, 0x07, 0xaf, 0x97, 0xa5, 0xe5, 0xee,
            0x64, 0xfa, 0x88, 0x3d, 0x10, 0x7e, 0xf9, 0xe5, 0x58, 0x47, 0x2c, 0x4e, 0xb9, 0xaa,
            0xae, 0xfa, 0x45, 0x9d,
        ];

        let key = PublicKey::from_str(npub).unwrap();

        assert_eq!(key.to_bytes(), bytes);
        assert_eq!(key.to_string(), npub);
    }

    #[test]
    fn rejects_invalid_npub_checksum() {
        let mut npub = Keypair::random().public_key().to_string();
        let last = npub.pop().unwrap();
        npub.push(if last == 'q' { 'p' } else { 'q' });

        assert!(PublicKey::from_str(&npub).is_err());
    }

    #[test]
    fn zbase32_still_parses() {
        let keypair = Keypair::random();
        let z32 = keypair.public_key().to_z32();

        assert_eq!(PublicKey::from_str(&z32).unwrap(), keypair.public_key());
    }

    #[test]
    fn sign_verify() {
        let keypair = Keypair::random();

        let message = b"Hello, world!";
        let signature = keypair.sign(message);

        assert!(keypair.verify(message, &signature).is_ok());

        let public_key = keypair.public_key();
        assert!(public_key.verify(message, &signature).is_ok());
        assert!(public_key.verify(b"other", &signature).is_err());
    }

    #[test]
    fn public_key_roundtrip() {
        let keypair = Keypair::random();
        let public_key = keypair.public_key();

        let parsed = PublicKey::try_from(public_key.as_bytes()).unwrap();

        assert_eq!(parsed, public_key);
        assert_eq!(parsed.to_bytes(), public_key.to_bytes());
    }

    #[test]
    fn parse_same_key_from_many_url_shapes() {
        let (_, npub) = npub_key();
        let key = PublicKey::from_str(&npub).unwrap();

        for input in [
            npub.clone(),
            format!("pk:{npub}"),
            format!("http://{npub}"),
            format!("https://{npub}"),
            format!("https://{npub}/foo/bar"),
            format!("https://foo.{npub}."),
            format!("https://foo.{npub}.#hash"),
            format!("https://foo@bar.{npub}.?q=v"),
            format!("https://foo@bar.{npub}.:8888?q=v"),
            format!("https://{npub}?foo=bar"),
            format!("https://{npub}#foo"),
            format!("https://{npub}:8888"),
            format!("https://foo.{npub}"),
            format!("https://foo.bar.{npub}"),
        ] {
            assert_eq!(
                PublicKey::from_str(&input).unwrap(),
                key,
                "failed to parse {input}"
            );
        }
    }

    #[test]
    fn to_uri() {
        let (_, npub) = npub_key();
        let expected = format!("pk:{npub}");

        let public_key: PublicKey = npub.as_str().try_into().unwrap();

        assert_eq!(public_key.to_uri_string(), expected);
    }

    #[test]
    fn serde() {
        let (_, npub) = npub_key();

        let public_key: PublicKey = npub.as_str().try_into().unwrap();

        let bytes = postcard::to_allocvec(&public_key).unwrap();

        assert_eq!(bytes, public_key.to_bytes())
    }

    #[test]
    fn invalid_key() {
        let key = [0xffu8; 32];

        assert_eq!(
            PublicKey::try_from(key.as_slice()),
            Err(PublicKeyError::InvalidSecp256k1PublicKey)
        );
    }

    #[cfg(not(wasm_browser))]
    mod fs_ops {
        use std::fs::write;

        use tempfile::NamedTempFile;

        use crate::Keypair;

        #[test]
        fn test_write_and_read_keypair() {
            let temp_file_path = NamedTempFile::new().unwrap().path().to_path_buf();

            let generated_keypair = Keypair::random();

            let write_keypair_result = generated_keypair.write_secret_key_file(&temp_file_path);
            assert!(write_keypair_result.is_ok());
            assert!(temp_file_path.exists());

            let read_keypair_result = Keypair::from_secret_key_file(&temp_file_path);
            assert!(read_keypair_result.is_ok());

            let read_keypair = read_keypair_result.unwrap();
            assert_eq!(generated_keypair.secret_key(), read_keypair.secret_key());
        }

        #[test]
        fn test_read_keypair_invalid_hex() {
            let temp_file_path = NamedTempFile::new().unwrap().path().to_path_buf();

            write(&temp_file_path, "invalidhex").unwrap();

            let read_keypair_result = Keypair::from_secret_key_file(&temp_file_path);
            assert!(read_keypair_result.is_err());
        }

        #[test]
        fn test_read_keypair_invalid_length() {
            let temp_file_path = NamedTempFile::new().unwrap().path().to_path_buf();

            write(&temp_file_path, "abcd").unwrap();

            let read_keypair_result = Keypair::from_secret_key_file(&temp_file_path);
            assert!(read_keypair_result.is_err());
        }

        #[test]
        fn test_read_keypair_invalid_scalar() {
            let temp_file_path = NamedTempFile::new().unwrap().path().to_path_buf();

            write(&temp_file_path, "00".repeat(32)).unwrap();

            let read_keypair_result = Keypair::from_secret_key_file(&temp_file_path);
            assert!(read_keypair_result.is_err());
        }
    }
}
