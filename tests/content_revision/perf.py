#!/usr/bin/env python3
"""Reproducible local benchmarks. Uses generated files; does not drop OS caches."""
import argparse
import json
import os
from pathlib import Path
import subprocess
import tempfile
import time

SCALES = {"small": (100, 1_000_000), "medium": (1_000, 50_000_000),
          "large": (10_000, 500_000_000), "stress": (50_000, 2_000_000_000)}


def measure(binary, root, args, run_label):
    with tempfile.TemporaryDirectory() as scratch:
        metrics = Path(scratch) / "time"
        started = time.perf_counter()
        result = subprocess.run(
            ["/usr/bin/time", "-f", "%M", "-o", str(metrics),
             str(binary), "-d", str(root), *args],
            stdout=subprocess.DEVNULL, stderr=subprocess.PIPE,
            env={**os.environ, "NO_COLOR": "1"})
        elapsed = time.perf_counter() - started
        if result.returncode:
            raise RuntimeError(result.stderr.decode(errors="replace"))
        return dict(run=run_label, command=args, seconds=round(elapsed, 4),
                    peak_rss_kib=int(metrics.read_text().strip()))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--binary", type=Path, required=True)
    parser.add_argument("--baseline", type=Path)
    parser.add_argument("--scales", nargs="+", choices=SCALES, default=list(SCALES))
    parser.add_argument("--evict-file-cache", action="store_true", help="Linux: fsync fixture files and advise DONTNEED before the first read")
    parser.add_argument("--output", type=Path, required=True)
    args = parser.parse_args()
    args.binary = args.binary.resolve()
    if args.baseline:
        args.baseline = args.baseline.resolve()
    rows = []
    for scale in args.scales:
        count, total_bytes = SCALES[scale]
        with tempfile.TemporaryDirectory(prefix="bender-perf-") as temp:
            root = Path(temp)
            package = root / "ip"
            (package / "rtl").mkdir(parents=True)
            (package / "include").mkdir()
            (package / "Bender.yml").write_text(
                "package: { name: ip }\nsources: [rtl/*.sv]\nexport_include_dirs: [include]\n")
            (package / "Bender.lock").write_text("packages: {}\n")
            block_size = total_bytes // count
            block = (b"// deterministic generated RTL input\n" * (block_size // 37 + 2))[:block_size]
            # File payloads are materialized, not sparse holes.
            block = block.ljust(block_size, b" ")
            for number in range(count):
                (package / "rtl" / f"{number:06}.sv").write_bytes(block)
            (package / "include" / "header.svh").write_text("`define WIDTH 8\n")
            (root / "Bender.yml").write_text(
                "package: { name: root }\ndependencies: { ip: { path: ip } }\n")
            first_label = "first_after_generation"
            if args.evict_file_cache:
                for file in package.rglob("*"):
                    if file.is_file():
                        with file.open("rb") as stream:
                            os.fsync(stream.fileno())
                            os.posix_fadvise(stream.fileno(), 0, 0, os.POSIX_FADV_DONTNEED)
                first_label = "file_cache_eviction_advised"
            measurements = [
                measure(args.binary, package, ["revision"], first_label),
                measure(args.binary, package, ["revision"], "repeat"),
                measure(args.binary, package, ["revision", "--verify"], "repeat"),
            ]
            measure(args.binary, root, ["update"], "setup")
            measurements.append(measure(args.binary, root, ["revision"], "root"))
            measurements.append(measure(args.binary, root, ["revision", "--verify"], "root_with_path_dependency"))
            for command in [["update"], ["checkout"], ["sources"], ["script", "flist"]]:
                measurements.append(measure(args.binary, root, command, "new"))
                if args.baseline:
                    measurements.append(measure(args.baseline, root, command, "baseline"))
                    # Baseline update clears content revisions; restore before new runs.
                    measure(args.binary, root, ["update"], "restore")
            (package / "Bender.yml").write_text(
                "package: { name: ip }\nexport_include_dirs: [rtl, include]\n")
            measurements.append(measure(args.binary, package, ["revision"], "include_scan"))
            rows.append(dict(scale=scale, generated_sources=count, source_bytes=total_bytes,
                             measurements=measurements))
            args.output.write_text(json.dumps(rows, indent=2) + "\n")
            print(f"{scale}: {count} sources, {total_bytes} bytes complete", flush=True)


if __name__ == "__main__":
    main()
