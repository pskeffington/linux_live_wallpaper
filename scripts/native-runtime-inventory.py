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


def run(command: list[str]) -> str:
    environment = os.environ | {"LC_ALL": "C"}
    return subprocess.run(command, check=True, capture_output=True, text=True, env=environment).stdout


def package_info(pacman: str, package: str) -> dict[str, str]:
    fields: dict[str, str] = {}
    for line in run([pacman, "-Qi", package]).splitlines():
        if ":" not in line:
            continue
        key, value = line.split(":", 1)
        fields[key.strip()] = value.strip()
    if fields.get("Name") != package:
        raise ValueError(f"pacman returned unexpected metadata for {package}")
    if not fields.get("Version"):
        raise ValueError(f"pacman did not report an installed version for {package}")
    return fields


def inventory(roots: list[str], pacman: str, pactree: str) -> dict[str, object]:
    packages: dict[str, dict[str, object]] = {}
    for root in roots:
        names = set(run([pactree, "-lu", root]).splitlines())
        if root not in names:
            names.add(root)
        for name in names:
            if not PACKAGE_NAME.fullmatch(name):
                raise ValueError(f"unexpected package name from pactree: {name!r}")
            if name not in packages:
                fields = package_info(pacman, name)
                licenses = fields.get("Licenses", "")
                packages[name] = {
                    "version": fields["Version"],
                    "license_metadata": licenses or "not reported",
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
