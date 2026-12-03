#!/usr/bin/env python3
"""Generate or verify a deterministic SPDX SBOM for Cargo.lock."""

from __future__ import annotations

import argparse
import difflib
import hashlib
import json
import os
import re
import sys
import tomllib
from datetime import datetime, timezone
from pathlib import Path
from urllib.parse import quote


ROOT = Path(__file__).resolve().parent.parent
LOCK_PATH = ROOT / "Cargo.lock"
MANIFEST_PATH = ROOT / "Cargo.toml"
OVERRIDES_PATH = ROOT / "sbom" / "license-overrides.toml"
DEFAULT_OUTPUT = ROOT / "sbom" / "linux-live-wallpaper.spdx.json"
TOOL_NAME = "linux-live-wallpaper SBOM generator"
DEPENDENCY_RE = re.compile(r"^(?P<name>[^ ]+)(?: (?P<version>[^ ]+))?(?: \((?P<source>.+)\))?$")


def read_toml(path: Path) -> dict:
    try:
        return tomllib.loads(path.read_text(encoding="utf-8"))
    except (OSError, tomllib.TOMLDecodeError) as error:
        raise ValueError(f"could not read TOML file {path}: {error}") from error


def crate_manifest_roots() -> list[Path]:
    cargo_home = Path(os.environ.get("CARGO_HOME", Path.home() / ".cargo"))
    source_root = cargo_home / "registry" / "src"
    return sorted(path for path in source_root.glob("*") if path.is_dir())


def package_metadata(package: dict, roots: list[Path], overrides: dict) -> tuple[str, str, str]:
    key = f"{package['name']}@{package['version']}"
    override = overrides.get(key, {})
    manifests = [
        root / f"{package['name']}-{package['version']}" / "Cargo.toml"
        for root in roots
    ]
    found = next((path for path in manifests if path.is_file()), None)
    if found is not None:
        metadata = read_toml(found).get("package", {})
        license_expression = metadata.get("license")
        repository = metadata.get("repository")
        if isinstance(repository, dict):
            repository = repository.get("url")
        if not license_expression:
            raise ValueError(f"{key} does not declare a Cargo license expression")
        if override and override.get("license") != license_expression:
            raise ValueError(
                f"{key} license override {override.get('license')!r} does not match "
                f"its manifest {license_expression!r}"
            )
        return (
            license_expression,
            repository or override.get("repository", "NOASSERTION"),
            override.get("manifest", "Cargo registry manifest"),
        )

    if not override.get("license"):
        raise ValueError(f"{key} source manifest is unavailable and has no reviewed override")
    return (
        override["license"],
        override.get("repository", "NOASSERTION"),
        override.get("manifest", "reviewed override"),
    )


def package_source(package: dict) -> str:
    source = package.get("source")
    if source is None:
        return "NOASSERTION"
    if source == "registry+https://github.com/rust-lang/crates.io-index":
        return (
            "https://crates.io/api/v1/crates/"
            f"{quote(package['name'], safe='-_.')}/{quote(package['version'], safe='-+.')}/download"
        )
    if source.startswith("registry+"):
        return source.removeprefix("registry+")
    if source.startswith("git+"):
        return source.removeprefix("git+")
    return source


def dependency_target(declaration: str, packages_by_name: dict[str, list[dict]]) -> dict:
    match = DEPENDENCY_RE.fullmatch(declaration)
    if match is None:
        raise ValueError(f"could not parse Cargo.lock dependency {declaration!r}")
    candidates = packages_by_name.get(match.group("name"), [])
    if match.group("version"):
        candidates = [item for item in candidates if item["version"] == match.group("version")]
    if match.group("source"):
        candidates = [item for item in candidates if item.get("source") == match.group("source")]
    if len(candidates) != 1:
        raise ValueError(
            f"Cargo.lock dependency {declaration!r} resolves to {len(candidates)} packages"
        )
    return candidates[0]


def make_sbom(created: str) -> dict:
    lock_bytes = LOCK_PATH.read_bytes()
    lock = tomllib.loads(lock_bytes.decode("utf-8"))
    manifest = read_toml(MANIFEST_PATH)["package"]
    overrides = read_toml(OVERRIDES_PATH).get("packages", {})
    roots = crate_manifest_roots()
    lock_packages = lock.get("package", [])
    root_package = next(
        (
            item
            for item in lock_packages
            if item["name"] == manifest["name"]
            and item["version"] == manifest["version"]
            and "source" not in item
        ),
        None,
    )
    if root_package is None:
        raise ValueError("Cargo.lock does not contain the root package")
    packages = [item for item in lock_packages if item is not root_package]
    package_ids = {
        (item["name"], item["version"], item.get("source")): f"SPDXRef-Cargo-{index:04d}"
        for index, item in enumerate(packages, start=1)
    }
    packages_by_name: dict[str, list[dict]] = {}
    for item in packages:
        packages_by_name.setdefault(item["name"], []).append(item)

    root_id = "SPDXRef-Root"
    document_packages = [
        {
            "SPDXID": root_id,
            "name": manifest["name"],
            "versionInfo": manifest["version"],
            "downloadLocation": manifest["repository"],
            "filesAnalyzed": False,
            "licenseConcluded": "NOASSERTION",
            "licenseDeclared": manifest["license"],
            "copyrightText": "NOASSERTION",
            "externalRefs": [
                {
                    "referenceCategory": "PACKAGE-MANAGER",
                    "referenceType": "purl",
                    "referenceLocator": f"pkg:cargo/{quote(manifest['name'], safe='-_.')}@{manifest['version']}",
                }
            ],
        }
    ]
    relationships = [{"spdxElementId": "SPDXRef-DOCUMENT", "relationshipType": "DESCRIBES", "relatedSpdxElement": root_id}]

    for item in packages:
        key = (item["name"], item["version"], item.get("source"))
        spdx_id = package_ids[key]
        license_expression, repository, license_source = package_metadata(item, roots, overrides)
        component = {
            "SPDXID": spdx_id,
            "name": item["name"],
            "versionInfo": item["version"],
            "downloadLocation": package_source(item),
            "filesAnalyzed": False,
            "licenseConcluded": "NOASSERTION",
            "licenseDeclared": license_expression,
            "copyrightText": "NOASSERTION",
            "externalRefs": [
                {
                    "referenceCategory": "PACKAGE-MANAGER",
                    "referenceType": "purl",
                    "referenceLocator": f"pkg:cargo/{quote(item['name'], safe='-_.')}@{item['version']}",
                }
            ],
            "sourceInfo": (
                f"Cargo.lock source: {item.get('source', 'root package')}; "
                f"license metadata: {license_source}; upstream: {repository}"
            ),
        }
        if "checksum" in item:
            component["checksums"] = [{"algorithm": "SHA256", "checksumValue": item["checksum"]}]
        document_packages.append(component)
        relationships.append(
            {"spdxElementId": "SPDXRef-DOCUMENT", "relationshipType": "DESCRIBES", "relatedSpdxElement": spdx_id}
        )
        for declaration in item.get("dependencies", []):
            dependency = dependency_target(declaration, packages_by_name)
            dependency_key = (dependency["name"], dependency["version"], dependency.get("source"))
            relationships.append(
                {
                    "spdxElementId": spdx_id,
                    "relationshipType": "DEPENDS_ON",
                    "relatedSpdxElement": package_ids[dependency_key],
                }
            )

    for declaration in root_package.get("dependencies", []):
        dependency = dependency_target(declaration, packages_by_name)
        dependency_key = (dependency["name"], dependency["version"], dependency.get("source"))
        relationships.append(
            {
                "spdxElementId": root_id,
                "relationshipType": "DEPENDS_ON",
                "relatedSpdxElement": package_ids[dependency_key],
            }
        )

    relationships = sorted(
        {tuple(sorted(relationship.items())) for relationship in relationships}, key=repr
    )
    relationships = [dict(relationship) for relationship in relationships]
    document = {
        "spdxVersion": "SPDX-2.3",
        "dataLicense": "CC0-1.0",
        "SPDXID": "SPDXRef-DOCUMENT",
        "name": f"{manifest['name']}-cargo-dependencies",
        "creationInfo": {
            "creators": [f"Tool: {TOOL_NAME}"],
            "created": created,
        },
        "packages": document_packages,
        "relationships": relationships,
    }
    namespace_content = json.dumps(document, sort_keys=True, separators=(",", ":")).encode("utf-8")
    namespace = hashlib.sha256(namespace_content).hexdigest()
    document["documentNamespace"] = f"https://spdx.org/spdxdocs/{manifest['name']}-{namespace}"
    return document


def current_timestamp() -> str:
    return datetime.now(timezone.utc).replace(microsecond=0).isoformat().replace("+00:00", "Z")


def serialize(document: dict) -> bytes:
    return (json.dumps(document, indent=2, sort_keys=True) + "\n").encode("utf-8")


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--output", type=Path, default=DEFAULT_OUTPUT)
    parser.add_argument("--check", action="store_true", help="verify the output matches Cargo.lock")
    parser.add_argument("--created", help="SPDX creation timestamp (RFC 3339)")
    args = parser.parse_args()

    try:
        if args.check:
            existing_bytes = args.output.read_bytes()
            existing = json.loads(existing_bytes)
            created = existing["creationInfo"]["created"]
        else:
            created = args.created or current_timestamp()
        generated = serialize(make_sbom(created))
        if args.check:
            if existing_bytes != generated:
                existing_lines = existing_bytes.decode("utf-8").splitlines()
                generated_lines = generated.decode("utf-8").splitlines()
                differences = list(
                    difflib.unified_diff(
                        existing_lines,
                        generated_lines,
                        fromfile="committed SBOM",
                        tofile="generated SBOM",
                        n=2,
                    )
                )
                summary = "\n".join(differences[:60])
                if len(differences) > 60:
                    summary += f"\n... {len(differences) - 60} more diff lines omitted"
                raise ValueError(
                    f"{args.output} is stale; regenerate it with {Path(__file__).name}\n{summary}"
                )
            print(f"Verified {args.output}")
        else:
            args.output.parent.mkdir(parents=True, exist_ok=True)
            args.output.write_bytes(generated)
            print(f"Wrote {args.output}")
    except (KeyError, OSError, ValueError, tomllib.TOMLDecodeError, json.JSONDecodeError) as error:
        print(f"SBOM generation failed: {error}", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
