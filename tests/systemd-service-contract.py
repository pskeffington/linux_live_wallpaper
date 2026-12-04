#!/usr/bin/env python3
"""Check the Linux Live Wallpaper user-service recovery and logout contract."""

from __future__ import annotations

import configparser
import sys
from pathlib import Path


def read_unit(path: Path) -> configparser.ConfigParser:
    # systemd permits repeated directives such as Environment=.
    unit = configparser.ConfigParser(interpolation=None, strict=False)
    unit.optionxform = str
    with path.open(encoding="utf-8") as stream:
        unit.read_file(stream)
    return unit


def require(condition: bool, message: str) -> None:
    if not condition:
        raise ValueError(message)


def validate(path: Path) -> None:
    unit = read_unit(path)
    require(unit.has_section("Unit"), "missing [Unit] section")
    require(unit.has_section("Service"), "missing [Service] section")

    session = "graphical-session.target"
    relationships = unit["Unit"]
    part_of = relationships.get("PartOf", "").split()
    before = relationships.get("Before", "").split()
    after = relationships.get("After", "").split()

    # PartOf propagates a graphical-session stop to the wallpaper service.
    require(session in part_of, f"service stop is not propagated from {session}")
    # systemd reverses ordering for stop jobs; Before makes the service stop first.
    require(session in before, f"service stop is not ordered before {session}")
    require(session not in after, f"conflicting After={session} ordering")

    service = unit["Service"]
    require(service.get("Type") == "simple", "service must use Type=simple")
    require(
        service.get("ExecStart", "").endswith(" --background"),
        "service must start the wallpaper in background mode",
    )
    require(
        service.get("ExecStopPost", "").endswith(" --restore-plasma-wallpaper"),
        "service stop must invoke wallpaper restoration",
    )
    require(service.get("Restart") == "on-failure", "service must recover from failures")
    require(service.get("RestartSec") == "5", "restart delay must be five seconds")
    require(
        not unit.has_section("Install"),
        "service must start through the KDE session hook, not default.target enablement",
    )

    print(f"Service recovery contract verified: {path}")


if __name__ == "__main__":
    if len(sys.argv) != 2:
        raise SystemExit("usage: systemd-service-contract.py UNIT_FILE")
    try:
        validate(Path(sys.argv[1]))
    except (OSError, configparser.Error, ValueError) as error:
        raise SystemExit(f"service recovery contract failed: {error}") from error
