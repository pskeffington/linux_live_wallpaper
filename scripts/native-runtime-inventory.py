#!/usr/bin/env python3
"""Record Arch's installed runtime package versions and declared licenses."""

from __future__ import annotations

import argparse
import datetime as dt
import hashlib
import json
import os
import re
import subprocess
import sys
from pathlib import Path


DEFAULT_ROOTS = ("linux-live-wallpaper",)
PACTREE_ENTRY = re.compile(r"^([A-Za-z0-9@._+-]+)(?:[<>=].*)?$")


def run(command: list[str]) -> str:
    environment = os.environ | {"LC_ALL": "C"}
    return subprocess.run(command, check=True, capture_output=True, text=True, env=environment).stdout


def parse_package_info(output: str) -> dict[str, dict[str, str]]:
    result: dict[str, dict[str, str]] = {}
    for block in output.strip().split("\n\n"):
        fields: dict[str, str] = {}
        current_field: str | None = None
        for line in block.splitlines():
            if ":" not in line:
                if current_field and line.strip():
                    fields[current_field] += f" {line.strip()}"
                continue
            key, value = line.split(":", 1)
            current_field = key.strip()
            fields[current_field] = value.strip()
        name = fields.get("Name")
        if name:
            result[name] = fields
    for name, fields in result.items():
        if not fields.get("Version"):
            raise ValueError(f"pacman did not report an installed version for {name}")
    return result


def package_info(pacman: str) -> dict[str, dict[str, str]]:
    return parse_package_info(run([pacman, "-Qi"]))


def package_license_files(
    package_name: str, license_root: Path = Path("/usr/share/licenses")
) -> list[dict[str, str]]:
    package_license_path = license_root / package_name
    package_license_dir = package_license_path.resolve()
    if not package_license_dir.is_dir():
        return []

    documents: list[dict[str, str]] = []
    for path in sorted(package_license_dir.rglob("*")):
        if path.is_symlink() or not path.is_file():
            continue
        contents = path.read_bytes()
        documents.append(
            {
                "path": str(package_license_path / path.relative_to(package_license_dir)),
                "sha256": hashlib.sha256(contents).hexdigest(),
            }
        )
    return documents


def inventory(roots: list[str], pacman: str, pactree: str) -> dict[str, object]:
    requested_names: set[str] = set()
    for root in roots:
        for line in run([pactree, "-lu", root]).splitlines():
            match = PACTREE_ENTRY.fullmatch(line)
            if match is None:
                raise ValueError(f"unexpected pactree entry for {root}: {line!r}")
            requested_names.add(match.group(1))
        requested_names.add(root)

    metadata = package_info(pacman)
    providers: dict[str, set[str]] = {}
    for package_name, fields in metadata.items():
        for capability in fields.get("Provides", "").split():
            match = PACTREE_ENTRY.fullmatch(capability)
            if match is not None:
                providers.setdefault(match.group(1), set()).add(package_name)

    package_names: set[str] = set()
    unresolved: set[str] = set()
    for name in requested_names:
        if name in metadata:
            package_names.add(name)
        elif name in providers:
            package_names.update(providers[name])
        else:
            unresolved.add(name)
    if unresolved:
        raise ValueError(f"no installed package provides: {', '.join(sorted(unresolved))}")

    packages = {
        name: {
            "version": fields["Version"],
            "license_metadata": fields.get("Licenses") or "not reported",
            "license_files": package_license_files(name),
        }
        for name, fields in metadata.items()
        if name in package_names
    }

    return {
        "schema": "linux-live-wallpaper-arch-runtime-inventory-v2",
        "generated_at": dt.datetime.now(dt.timezone.utc).isoformat(timespec="seconds"),
        "distribution": "Arch Linux",
        "roots": sorted(roots),
        "closure_method": "pactree -lu against the local database; virtual capabilities resolved from installed Provides metadata",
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
