"""Verify the lock before Cargo can execute dependency build scripts."""
import concurrent.futures
import datetime as dt
import json
import re
import tomllib
import urllib.request
from pathlib import Path


def verify(package):
    name = package["name"]
    if name == "codex-claude-context" and "source" not in package:
        return
    if (package.get("source") != "registry+https://github.com/rust-lang/crates.io-index"
            or not re.fullmatch(r"[a-z0-9_-]+", name)):
        raise ValueError(f"Unexpected source for {name}")
    prefix = (str(len(name)) if len(name) < 3 else
              "3/" + name[0] if len(name) == 3 else name[:2] + "/" + name[2:4])
    with urllib.request.urlopen(f"https://index.crates.io/{prefix}/{name}", timeout=30) as response:
        entry = next(row for row in map(json.loads, response) if row["vers"] == package["version"])
    age = dt.datetime.now(dt.timezone.utc) - dt.datetime.fromisoformat(entry["pubtime"])
    if entry["yanked"] or entry["cksum"] != package["checksum"] or age < dt.timedelta(hours=48):
        raise ValueError(f"{name} failed checksum, yank or 48-hour age policy")


if __name__ == "__main__":
    packages = tomllib.loads(Path("Cargo.lock").read_text())["package"]
    with concurrent.futures.ThreadPoolExecutor(5) as pool:
        list(pool.map(verify, packages))
    print("Cargo.lock passed registry checks")
