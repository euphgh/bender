use super::*;
use sha2::{Digest, Sha256};
use std::fs;

#[test]
fn revision_parser_is_strict_and_versioned() {
    let value = ContentRevision::from_digest([0xab; 32]);
    assert_eq!(value.to_string().parse::<ContentRevision>().unwrap(), value);
    assert_eq!(value.info().protocol_version, 1);
    assert_eq!(value.info().algorithm, HashAlgorithm::Sha256);
    for invalid in [
        "",
        "deadbeef",
        "sha256-v1:",
        &format!("sha256-v1:{}", "A".repeat(64)),
        &format!("sha256-v1:{}", "g".repeat(64)),
        &format!("sha256-v1:{}", "a".repeat(63)),
        &format!("sha256-v1:{}", "a".repeat(65)),
        &format!("sha256-v1:{}\n", "a".repeat(64)),
    ] {
        assert!(
            matches!(
                invalid.parse::<ContentRevision>(),
                Err(RevisionError::InvalidRevisionFormat(_))
            ),
            "{invalid}"
        );
    }
    for prefix in ["sha256:", "sha256-v2:", "blake2-v1:"] {
        assert!(matches!(
            format!("{prefix}{}", "a".repeat(64)).parse::<ContentRevision>(),
            Err(RevisionError::UnsupportedRevisionFormat(_))
        ));
    }
}

#[test]
fn golden_vectors_match_every_encoded_byte_and_digest() {
    let cases: serde_json::Value =
        serde_json::from_str(include_str!("../../tests/content_revision/golden.json")).unwrap();
    for case in cases.as_array().unwrap() {
        let mut records = Vec::new();
        for record in case["records"].as_array().unwrap() {
            let path = record["path"].as_str().unwrap();
            let bytes: Vec<u8> = case["files"][path]
                .as_array()
                .unwrap()
                .iter()
                .map(|v| v.as_u64().unwrap() as u8)
                .collect();
            let digest: [u8; 32] = Sha256::digest(&bytes).into();
            assert_eq!(hex(&digest), record["digest"].as_str().unwrap());
            records.push((path.to_owned(), digest));
        }
        let mut encoded = Vec::new();
        hash::encode_records(&records, |bytes| encoded.extend_from_slice(bytes));
        assert_eq!(hex(&encoded), case["encoded_hex"].as_str().unwrap());
        assert_eq!(
            ContentRevision::from_digest(Sha256::digest(&encoded).into()).to_string(),
            case["revision"].as_str().unwrap()
        );
    }
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

#[test]
fn hashing_order_duplicates_and_large_binary_stream_are_stable() {
    let dir = tempfile::tempdir().unwrap();
    let mut files = Vec::new();
    for (path, data) in [("z", vec![0xff; 200_001]), ("a", vec![0; 65_537])] {
        let absolute_path = dir.path().join(path);
        fs::write(&absolute_path, data).unwrap();
        files.push(ManagedFile {
            relative_path: path.to_owned(),
            absolute_path,
        });
    }
    let before = hash_managed_files(&files).unwrap();
    files.reverse();
    files.push(files[0].clone());
    assert_eq!(before, hash_managed_files(&files).unwrap());
}

#[test]
fn concurrent_modification_is_detected_instead_of_cached() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path().join("rtl.sv");
    fs::write(&p, "old").unwrap();
    let before = hash::stamp(&p).unwrap();
    fs::write(&p, "changed while being read").unwrap();
    let err = hash::check_stamp(&p, &before).unwrap_err();
    assert!(err.to_string().contains("ConcurrentModification"));
    fs::remove_file(&p).unwrap();
    assert!(hash::check_stamp(&p, &before).is_err());
}
