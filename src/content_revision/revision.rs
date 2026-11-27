use std::{fmt, str::FromStr};

use super::RevisionError;

/// A SHA-256 digest under the complete content revision protocol v1.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ContentRevision {
    digest: [u8; 32],
}

impl ContentRevision {
    pub fn from_digest(digest: [u8; 32]) -> Self {
        Self { digest }
    }
    pub fn as_bytes(&self) -> &[u8; 32] {
        &self.digest
    }
    pub fn info(&self) -> RevisionInfo {
        RevisionInfo {
            algorithm: HashAlgorithm::Sha256,
            protocol_version: 1,
            digest: self.digest,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HashAlgorithm {
    Sha256,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RevisionInfo {
    pub algorithm: HashAlgorithm,
    pub protocol_version: u32,
    pub digest: [u8; 32],
}

impl fmt::Display for ContentRevision {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("sha256-v1:")?;
        for byte in self.digest {
            write!(f, "{byte:02x}")?;
        }
        Ok(())
    }
}

impl FromStr for ContentRevision {
    type Err = RevisionError;
    fn from_str(value: &str) -> Result<Self, Self::Err> {
        let Some(hex) = value.strip_prefix("sha256-v1:") else {
            return Err(if value.contains(':') {
                RevisionError::UnsupportedRevisionFormat(value.to_owned())
            } else {
                RevisionError::InvalidRevisionFormat(value.to_owned())
            });
        };
        if hex.len() != 64
            || !hex
                .bytes()
                .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
        {
            return Err(RevisionError::InvalidRevisionFormat(value.to_owned()));
        }
        let mut digest = [0; 32];
        for (byte, pair) in digest.iter_mut().zip(hex.as_bytes().as_chunks::<2>().0) {
            fn digit(b: u8) -> u8 {
                if b <= b'9' { b - b'0' } else { b - b'a' + 10 }
            }
            *byte = digit(pair[0]) * 16 + digit(pair[1]);
        }
        Ok(Self { digest })
    }
}
