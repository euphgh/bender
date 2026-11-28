#!/usr/bin/env python3
"""Exercise the last pre-feature binary against new locks using local fixtures."""
import argparse
import json
import os
from pathlib import Path
import subprocess
import tempfile
import time


def run(binary, root, *args, expected=0):
    start = time.perf_counter()
    output = subprocess.run([str(binary), "-d", str(root), *args],
                            capture_output=True, env={**os.environ, "NO_COLOR": "1"})
    if (output.returncode == 0) != (expected == 0):
        raise RuntimeError(f"{args}: {output.returncode}: {output.stderr.decode(errors='replace')}")
    return output, round(time.perf_counter() - start, 5)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--binary", type=Path, required=True)
    parser.add_argument("--baseline", type=Path, required=True)
    parser.add_argument("--output", type=Path, required=True)
    args = parser.parse_args()
    new, old = args.binary.resolve(), args.baseline.resolve()
    results = {}
    with tempfile.TemporaryDirectory(prefix="bender-compat-") as temp:
        root = Path(temp)
        (root / "ip").mkdir()
        (root / "Bender.yml").write_text("package: { name: root }\ndependencies: { ip: { path: ip } }\n")
        (root / "ip/Bender.yml").write_text("package: { name: ip }\nsources: [rtl.sv]\n")
        (root / "ip/rtl.sv").write_text("module top; endmodule\n")
        run(new, root, "update")
        original = (root / "Bender.lock").read_bytes()
        run(old, root, "packages")
        run(old, root, "checkout")
        assert original == (root / "Bender.lock").read_bytes()
        (root / "ip/rtl.sv").write_text("module changed; endmodule\n")
        run(new, root, "checkout", expected=1)
        run(old, root, "checkout")
        results["old_reads_new_lock"] = True
        results["old_checkout_checks_content"] = False
        run(old, root, "update")
        assert "revision: null" in (root / "Bender.lock").read_text()
        results["old_update_resets_content_revision_to_null"] = True
        output, _ = run(new, root, "verify")
        assert b"UNLOCKED_PATH" in output.stderr
        run(new, root, "verify", "--strict", expected=1)
        run(new, root, "update")
        run(new, root, "verify", "--strict")
        results["new_legacy_warning_strict_rejection_and_relock"] = True

        origin = root / "origin"
        origin.mkdir()
        (origin / "Bender.yml").write_text("package: { name: gitip }\nsources: [rtl.sv]\n")
        (origin / "rtl.sv").write_text("module gitip; endmodule\n")
        for cmd in [["init", "-q"], ["add", "."],
                    ["-c", "user.name=Test", "-c", "user.email=test@example.invalid", "commit", "-qm", "initial"]]:
            subprocess.run(["git", "-C", str(origin), *cmd], check=True, capture_output=True)
        (root / "Bender.yml").write_text(
            f"package: {{ name: root }}\ndependencies: {{ gitip: {{ git: '{origin}', rev: HEAD }} }}\n")
        run(new, root, "update")
        timings = []
        for command in ["update", "checkout", "sources", "script"]:
            command_args = [command] + (["flist"] if command == "script" else [])
            old_out, old_time = run(old, root, "-vv", *command_args)
            new_out, new_time = run(new, root, "-vv", *command_args)
            assert old_out.stdout == new_out.stdout
            assert b"content revision hash:" not in new_out.stderr
            timings.append(dict(command=command_args, baseline_seconds=old_time, new_seconds=new_time))
        results["pure_git_stdout_unchanged_and_no_content_hash"] = True
        results["pure_git_timings"] = timings
    args.output.write_text(json.dumps(results, indent=2) + "\n")
    print(json.dumps(results, indent=2))


if __name__ == "__main__":
    main()
