#!/usr/bin/env python3
"""Check the AUR publish workflow can submit the initial empty pkgbase safely."""

from pathlib import Path
import subprocess
import tempfile


def main() -> int:
    workflow = Path(".github/workflows/publish-aur.yml").read_text(encoding="utf-8")
    required = (
        "environment: aur-publish",
        "AUR_SSH_PRIVATE_KEY: ${{ secrets.AUR_SSH_PRIVATE_KEY }}",
        "AUR_KNOWN_HOSTS: ${{ vars.AUR_KNOWN_HOSTS }}",
        "ssh-keygen -F aur.archlinux.org",
        "ssh-add -",
        "git -c init.defaultBranch=master clone",
        "ssh://aur@aur.archlinux.org/linux-live-wallpaper.git",
        "git status --porcelain -- PKGBUILD .SRCINFO",
        "git push origin \"HEAD:$branch\"",
    )
    missing = [part for part in required if part not in workflow]
    if missing:
        raise SystemExit(f"AUR publish workflow contract is missing: {missing}")
    if "git clone https://aur.archlinux.org/linux-live-wallpaper.git" in workflow:
        raise SystemExit("AUR bootstrap must clone through SSH so a new empty pkgbase can be created")

    known_hosts = workflow.index("ssh-keygen -F aur.archlinux.org")
    agent = workflow.index('eval "$(ssh-agent -s)"')
    add_key = workflow.index("ssh-add -")
    clone = workflow.index("ssh://aur@aur.archlinux.org/linux-live-wallpaper.git")
    if not known_hosts < agent < add_key < clone:
        raise SystemExit("verified AUR host and SSH key must be ready before cloning")
    dirty_check = workflow.index('if [[ -z "$(git status --porcelain -- PKGBUILD .SRCINFO)" ]]')
    stage_files = workflow.index("git add PKGBUILD .SRCINFO")
    if not clone < dirty_check < stage_files:
        raise SystemExit("the workflow must detect new untracked package files before staging them")

    with tempfile.TemporaryDirectory(prefix="llw-empty-aur-") as temporary:
        root = Path(temporary)
        remote = root / "aur.git"
        checkout = root / "checkout"
        subprocess.run(["git", "init", "--bare", str(remote)], check=True, capture_output=True)
        subprocess.run(
            [
                "git",
                "-c",
                "init.defaultBranch=master",
                "clone",
                str(remote),
                str(checkout),
            ],
            check=True,
            capture_output=True,
        )
        branch = subprocess.run(
            ["git", "-C", str(checkout), "branch", "--show-current"],
            check=True,
            capture_output=True,
            text=True,
        ).stdout.strip()
        if branch != "master":
            raise SystemExit(f"first AUR clone selected {branch!r}; expected master")
        (checkout / "PKGBUILD").write_text("pkgname=contract\n", encoding="utf-8")
        (checkout / ".SRCINFO").write_text("pkgbase = contract\n", encoding="utf-8")
        dirty = subprocess.run(
            ["git", "-C", str(checkout), "status", "--porcelain", "--", "PKGBUILD", ".SRCINFO"],
            check=True,
            capture_output=True,
            text=True,
        ).stdout
        if not dirty.strip():
            raise SystemExit("initial untracked AUR package files were not detected for upload")
        subprocess.run(["git", "-C", str(checkout), "add", "PKGBUILD", ".SRCINFO"], check=True)
        subprocess.run(
            [
                "git",
                "-C",
                str(checkout),
                "-c",
                "user.name=Workflow Contract",
                "-c",
                "user.email=workflow-contract@example.invalid",
                "commit",
                "-m",
                "initial AUR package",
            ],
            check=True,
            capture_output=True,
        )
        clean = subprocess.run(
            ["git", "-C", str(checkout), "status", "--porcelain", "--", "PKGBUILD", ".SRCINFO"],
            check=True,
            capture_output=True,
            text=True,
        ).stdout
        if clean.strip():
            raise SystemExit("AUR package files remain dirty after commit")
        subprocess.run(["git", "-C", str(checkout), "push", "origin", "HEAD:master"], check=True)
        subprocess.run(
            ["git", "--git-dir", str(remote), "show-ref", "--verify", "refs/heads/master"],
            check=True,
            capture_output=True,
        )

    print("AUR workflow ordering and empty-pkgbase bootstrap verified.")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
