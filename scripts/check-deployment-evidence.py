#!/usr/bin/env python3
"""Check that recorded testnet evidence is well formed and consistent.

This does not rebuild the contract. It checks that every evidence file parses,
carries the expected fields, and agrees with the wasm hash the web app uses to
deploy new guilds.

Usage: python3 scripts/check-deployment-evidence.py
"""

import json
import pathlib
import re
import sys

ROOT = pathlib.Path(__file__).resolve().parent.parent
EVIDENCE_DIR = ROOT / "docs" / "testnet"
CONFIG = ROOT / "web" / "src" / "config.ts"
README = ROOT / "README.md"

HASH_RE = re.compile(r"^[0-9a-f]{64}$")
CONTRACT_RE = re.compile(r"^C[A-Z2-7]{55}$")


def fail(message: str) -> None:
    print(f"Error: {message}")
    sys.exit(1)


def main() -> None:
    files = sorted(EVIDENCE_DIR.glob("*.json"))
    if not files:
        fail("no testnet evidence files found")

    hashes: dict[str, str] = {}
    for path in files:
        try:
            data = json.loads(path.read_text())
        except json.JSONDecodeError as exc:
            fail(f"{path.name} is not valid JSON: {exc}")

        for key in ("scenario", "network", "status", "started_at", "contract_id", "wasm_sha256", "steps"):
            if key not in data:
                fail(f"{path.name} is missing '{key}'")
        if data["status"] != "passed":
            fail(f"{path.name} status is {data['status']!r}, expected 'passed'")
        if not HASH_RE.match(str(data["wasm_sha256"])):
            fail(f"{path.name} wasm_sha256 is not a lowercase SHA-256 hex string")
        if not CONTRACT_RE.match(str(data["contract_id"])):
            fail(f"{path.name} contract_id is not a Stellar contract address")
        if not isinstance(data["steps"], list) or not data["steps"]:
            fail(f"{path.name} has no recorded steps")
        for index, step in enumerate(data["steps"]):
            if not isinstance(step, dict) or not step.get("step"):
                fail(f"{path.name} step {index} has no description")
        hashes[path.name] = data["wasm_sha256"]

    latest = {
        name: value
        for name, value in hashes.items()
        if name.endswith("2026-11-27T00-24-16Z.json")
    }
    if not latest:
        fail("no v2 deployment evidence for 2026-11-27 found")
    if len(set(latest.values())) != 1:
        fail(f"v2 evidence files disagree on the wasm hash: {latest}")
    deployed = next(iter(latest.values()))

    config_text = CONFIG.read_text()
    config_match = re.search(r"GUILD_WASM_HASH\s*=.*?default.*?'([0-9a-f]{64})'", config_text, re.S)
    if config_match is None:
        config_match = re.search(r"GUILD_WASM_HASH\s*=.*?'([0-9a-f]{64})'", config_text, re.S)
    if config_match is None:
        fail("could not read GUILD_WASM_HASH from web/src/config.ts")
    configured = config_match.group(1)
    if configured != deployed:
        fail(
            "web/src/config.ts GUILD_WASM_HASH "
            f"({configured}) does not match the deployed hash ({deployed})"
        )

    readme_text = README.read_text()
    if deployed[:8] not in readme_text or deployed[-4:] not in readme_text:
        fail("README.md does not mention the deployed wasm hash")

    print(f"Deployment evidence OK: {len(files)} files, wasm {deployed}")


if __name__ == "__main__":
    main()
