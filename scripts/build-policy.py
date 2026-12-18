"""Reject new executable Cargo targets before compilation."""
import json
import sys

allowed = {
    "libc": "0.2.189",
    "proc-macro2": "1.0.107",
    "quote": "1.0.47",
    "serde": "1.0.230",
    "serde_core": "1.0.230",
    "serde_derive": "1.0.230",
    "serde_json": "1.0.157",
    "zmij": "1.0.23",
}

for package in json.load(sys.stdin)["packages"]:
    for target in package["targets"]:
        if {"custom-build", "proc-macro"}.intersection(target["kind"]):
            if allowed.get(package["name"]) != package["version"] or not package["source"]:
                raise SystemExit(f"Review build-time code in {package['id']} before allowing it")
print("Build script and procedural macro allowlist passed")
