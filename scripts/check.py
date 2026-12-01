#!/usr/bin/env python3
"""Shared macOS, Windows and Linux checks; run inside the platform build environment."""
import os
from pathlib import Path
import subprocess
import sys

os.chdir(Path(__file__).resolve().parent.parent)
# A failing step doesn't stop the rest: every step runs, then the failed ones are listed.
failed = []
def cargo(*args):
    if subprocess.run(["cargo", *args]).returncode != 0:
        failed.append(" ".join(["cargo", *args]))

cargo("test", "--release", "--workspace", "--locked", "--no-fail-fast")
# tools/vendor-sync is its own workspace (the patch series tool, vendor/PATCHES.md); a cold build takes seconds.
cargo("test", "--locked", "--manifest-path", "tools/vendor-sync/Cargo.toml", "--target-dir", "target/tools", "--no-fail-fast")
cargo("clippy", "--release", "--workspace", "--locked", "--all-targets", "--", "-D", "warnings")

if failed:
    print("\nFailed:\n" + "\n".join(f"  {f}" for f in failed), file=sys.stderr)
    sys.exit(1)
print("All checks passed")
