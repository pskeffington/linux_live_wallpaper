#!/usr/bin/env python3
"""Record Arch's installed runtime package versions and declared licenses."""

from __future__ import annotations

import argparse
import datetime as dt
import json
import os
import re
import subprocess
import sys
from pathlib import Path


DEFAULT_ROOTS = ("linux-live-wallpaper",)
PACKAGE_NAME = re.compile(r"^[A-Za-z0-9@._+-]+$")
PACTREE_ENTRY = re.compile(r"^([A-Za-z0-9@._+-]+)(?:[<>=].*)?$")


def run(command: list[str]) -> str:
    environment = os.environ | {"LC_ALL": "C"}
    return subprocess.run(command, check=True, capture_output=True, text=True, env=environment).stdout


def package_info(pacman: str, packages: set[str]) -> dict[str, dict[str, str]]:
    result: dict[str, dict[str, str]] = {}
    output = run([pacman, "-Qi", *sorted(packages)])
    for block in output.strip().split("\n\n"):
        fields: dict[str, str] = {}
        for line in block.splitlines():
            if ":" not in line:
                continue
            key, value = line.split(":", 1)
            fields[key.strip()] = value.strip()
        name = fields.get("Name")
        if name in packages:
            result[name] = fields
    missing = packages - result.keys()
    if missing:
        raise ValueError(f"pacman omitted package metadata: {', '.join(sorted(missing))}")
    for name, fields in result.items():
        if not fields.get("Version"):
            raise ValueError(f"pacman did not report an installed version for {name}")
    return result


def inventory(roots: list[str], pacman: str, pactree: str) -> dict[str, object]:
    package_names: set[str] = set()
    for root in roots:
        for line in run([pactree, "-lu", root]).splitlines():
            match = PACTREE_ENTRY.fullmatch(line)
            if match is None:
                raise ValueError(f"unexpected pactree entry for {root}: {line!r}")
            package_names.add(match.group(1))
        package_names.add(root)
    for name in package_names:
        if not PACKAGE_NAME.fullmatch(name):
            raise ValueError(f"unexpected package name from pactree: {name!r}")

    metadata = package_info(pacman, package_names)
    packages = {
        name: {
            "version": fields["Version"],
            "license_metadata": fields.get("Licenses") or "not reported",
        }
        for name, fields in metadata.items()
    }

    return {
        "schema": "linux-live-wallpaper-arch-runtime-inventory-v1",
        "generated_at": dt.datetime.now(dt.timezone.utc).isoformat(timespec="seconds"),
        "distribution": "Arch Linux",
        "roots": sorted(roots),
        "closure_method": "pactree -lu against the installed local package database",
        "license_source": "pacman -Qi Licenses field; upstream package metadata, not a legal conclusion",
        "legal_review": "not performed",
        "packages": [{"name": name, **packages[name]} for name in sorted(packages)],
    }


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--output", required=True, type=Path)
    parser.add_argument("--roots", nargs="+", default=list(DEFAULT_ROOTS))
    parser.add_argument("--pacman", default="pacman")
    parser.add_argument("--pactree", default="pactree")
    args = parser.parse_args()
    try:
        result = inventory(args.roots, args.pacman, args.pactree)
        args.output.parent.mkdir(parents=True, exist_ok=True)
        args.output.write_text(json.dumps(result, indent=2, ensure_ascii=False) + "\n", encoding="utf-8")
    except (OSError, ValueError, subprocess.CalledProcessError) as error:
        print(f"native runtime inventory failed: {error}", file=sys.stderr)
        return 1
    print(f"Recorded {len(result['packages'])} Arch runtime packages in {args.output}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
