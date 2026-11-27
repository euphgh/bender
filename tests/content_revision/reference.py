#!/usr/bin/env python3
"""Independent Protocol v1 encoder; verify committed vectors without rewriting them."""
import hashlib
import json
import struct
from pathlib import Path


def encode(files):
    records = []
    encoded = bytearray(b"bender-content-revision\0" + struct.pack(">IQ", 1, len(files)))
    for path, content in sorted(files.items(), key=lambda item: item[0].encode("utf-8")):
        path_bytes = path.encode("utf-8")
        digest = hashlib.sha256(bytes(content)).digest()
        encoded.extend(struct.pack(">Q", len(path_bytes)) + path_bytes + digest)
        records.append({"path": path, "digest": digest.hex()})
    return records, encoded.hex(), "sha256-v1:" + hashlib.sha256(encoded).hexdigest()


def main():
    cases = json.loads(Path(__file__).with_name("golden.json").read_text(encoding="utf-8"))
    for case in cases:
        records, encoded, revision = encode(case["files"])
        assert records == case["records"], case["name"]
        assert encoded == case["encoded_hex"], case["name"]
        assert revision == case["revision"], case["name"]
    print(f"CONTENT_REVISION_GOLDEN_PASS: {len(cases)} vectors")


if __name__ == "__main__":
    main()
