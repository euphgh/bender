use std::{
    fs::{self, File, Metadata},
    io::Read,
    path::Path,
    time::SystemTime,
};

use super::{ContentRevision, ManagedFile, RevisionError};
use crate::Result;
use sha2::{Digest, Sha256};

const DOMAIN: &[u8] = b"bender-content-revision\0";

/// A change detector, not a content cache or an atomic snapshot guarantee.
#[derive(Debug, PartialEq, Eq)]
pub(super) struct Stamp {
    length: u64,
    modified: Option<SystemTime>,
    #[cfg(unix)]
    identity: (u64, u64, i64, i64),
}

impl Stamp {
    fn from_metadata(meta: &Metadata) -> Self {
        Self {
            length: meta.len(),
            modified: meta.modified().ok(),
            #[cfg(unix)]
            identity: {
                use std::os::unix::fs::MetadataExt;
                (meta.dev(), meta.ino(), meta.ctime(), meta.ctime_nsec())
            },
        }
    }
}

pub(super) fn stamp(path: &Path) -> std::result::Result<Stamp, RevisionError> {
    let meta = fs::symlink_metadata(path).map_err(|source| RevisionError::SourceReadError {
        path: path.to_owned(),
        source,
    })?;
    if meta.file_type().is_symlink() {
        return Err(RevisionError::SymlinkNotSupported(path.to_owned()));
    }
    if !meta.is_file() {
        return Err(RevisionError::UnsupportedFileType(path.to_owned()));
    }
    Ok(Stamp::from_metadata(&meta))
}

pub(super) fn check_stamp(path: &Path, expected: &Stamp) -> std::result::Result<(), RevisionError> {
    if stamp(path).as_ref().is_ok_and(|actual| actual == expected) {
        Ok(())
    } else {
        Err(RevisionError::ConcurrentModification(path.to_owned()))
    }
}

fn file_digest(path: &Path, expected: &Stamp) -> Result<[u8; 32]> {
    let mut file = File::open(path).map_err(|source| RevisionError::SourceReadError {
        path: path.to_owned(),
        source,
    })?;
    let opened = file
        .metadata()
        .map_err(|source| RevisionError::SourceReadError {
            path: path.to_owned(),
            source,
        })?;
    if Stamp::from_metadata(&opened) != *expected {
        return Err(RevisionError::ConcurrentModification(path.to_owned()).into());
    }
    let mut hash = Sha256::new();
    let mut buf = [0; 64 * 1024];
    loop {
        let count = file
            .read(&mut buf)
            .map_err(|source| RevisionError::SourceReadError {
                path: path.to_owned(),
                source,
            })?;
        if count == 0 {
            break;
        }
        hash.update(&buf[..count]);
    }
    check_stamp(path, expected)?;
    Ok(hash.finalize().into())
}

pub(super) fn encode_records(records: &[(String, [u8; 32])], mut write: impl FnMut(&[u8])) {
    write(DOMAIN);
    write(&1u32.to_be_bytes());
    write(&(records.len() as u64).to_be_bytes());
    for (path, digest) in records {
        write(&(path.len() as u64).to_be_bytes());
        write(path.as_bytes());
        write(digest);
    }
}

/// Hash a validated collection. Sort and deduplicate paths before encoding.
pub fn hash_managed_files(files: &[ManagedFile]) -> Result<ContentRevision> {
    let mut sorted: Vec<_> = files.iter().collect();
    sorted.sort_by(|a, b| a.relative_path.as_bytes().cmp(b.relative_path.as_bytes()));
    sorted.dedup_by(|a, b| a.relative_path == b.relative_path);
    let stamps = sorted
        .iter()
        .map(|f| stamp(&f.absolute_path))
        .collect::<std::result::Result<Vec<_>, _>>()?;
    let records = sorted
        .iter()
        .zip(&stamps)
        .map(|(file, stamp)| {
            Ok((
                file.relative_path.clone(),
                file_digest(&file.absolute_path, stamp)?,
            ))
        })
        .collect::<Result<Vec<_>>>()?;
    for (file, expected) in sorted.iter().zip(&stamps) {
        check_stamp(&file.absolute_path, expected)?;
    }
    let mut hash = Sha256::new();
    encode_records(&records, |bytes| hash.update(bytes));
    Ok(ContentRevision::from_digest(hash.finalize().into()))
}
