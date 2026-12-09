#!/usr/bin/env python3
"""Dev builds and release notes: the second half of the plan for .github/workflows/release.yml.

Reads the stable plan (release_plan.py's output) and the checkout's git history and tags, and
prints one JSON object:

  "dev":   the bots to build as unsigned dev prereleases: every bot in sources/ that is not in
           the stable plan and whose build inputs changed since its newest release tag
           (<dir>-v<version>, a stable or a dev one). A bot with no release tag yet counts as
           changed. The tag is <dir>-v<next patch>-dev.<run number> (or the manifest's version
           -dev.<run number> when that version has no row yet, as for a refused bot).
  "notes": one entry per release this run makes, stable and dev, for the notes job: the tag
           and the previous stable tag of that bot (empty for a first release).

A bot's build inputs are its directory (Markdown aside), rust-toolchain.toml, the parts of the
workspace Cargo.toml that reach it (everything but the member list and the workspace
dependencies it doesn't use), and its dependency closure in Cargo.lock. So adding a bot, or a
dependency of another bot, makes no dev build of the others; a new SDK pin makes one of each.
It is state, not the push's diff: a push the concurrency group skipped is still covered, and a
rerun after a dev release plans nothing.

Usage: dev_plan.py REPO_ROOT STABLE_PLAN_JSON RUN_NUMBER
"""

import json
import re
import subprocess
import sys
import tomllib
from pathlib import Path

VERSION = re.compile(r"^(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)(?:-([0-9A-Za-z.-]+))?$")
DEV = re.compile(r"^dev\.([0-9]+)$")
DIR = re.compile(r"^[a-z0-9][a-z0-9-]*$")


def git(root: Path, *args: str) -> str:
    return subprocess.run(["git", "-C", str(root), *args], check=True, capture_output=True, text=True).stdout


def show(root: Path, rev: str, path: str) -> str | None:
    """A file's text at a revision, or None where it doesn't exist."""
    r = subprocess.run(["git", "-C", str(root), "show", f"{rev}:{path}"], capture_output=True, text=True)
    return r.stdout if r.returncode == 0 else None


def semver_key(version: str):
    """Sort key: a release sorts after its prereleases; dev.N by N."""
    m = VERSION.match(version)
    if not m:
        return None
    major, minor, patch, pre = int(m[1]), int(m[2]), int(m[3]), m[4]
    if pre is None:
        return (major, minor, patch, 1, ())
    parts = tuple((0, int(p), "") if p.isdigit() else (1, 0, p) for p in pre.split("."))
    return (major, minor, patch, 0, parts)


def release_tags(root: Path, directory: str) -> list[tuple[str, str]]:
    """(tag, version) of every <dir>-v<version> tag, newest version first."""
    prefix = f"{directory}-v"
    tags = []
    for tag in git(root, "tag", "--list", f"{prefix}*").split():
        version = tag[len(prefix) :]
        if semver_key(version) is not None:
            tags.append((tag, version))
    return sorted(tags, key=lambda t: semver_key(t[1]), reverse=True)


def is_dev(version: str) -> bool:
    m = VERSION.match(version)
    return bool(m and m[4] and DEV.match(m[4]))


def lock_closure(lock_text: str | None, crate: str) -> list | None:
    """The packages a crate builds from, as (name, version, source, checksum) rows."""
    if lock_text is None:
        return None
    packages = tomllib.loads(lock_text).get("package", [])
    by_name: dict[str, list[dict]] = {}
    for p in packages:
        by_name.setdefault(p["name"], []).append(p)

    def find(dep: str) -> dict | None:
        # A dependency is "name", "name version" or "name version (source)".
        name, *rest = dep.split(" ")
        candidates = by_name.get(name, [])
        if rest:
            candidates = [p for p in candidates if p.get("version") == rest[0]] or candidates
        return candidates[0] if candidates else None

    root = find(crate)
    if root is None:
        return None
    seen, stack = {}, [root]
    while stack:
        p = stack.pop()
        key = (p["name"], p.get("version", ""))
        if key in seen:
            continue
        seen[key] = (p["name"], p.get("version", ""), p.get("source", ""), p.get("checksum", ""))
        for dep in p.get("dependencies", []):
            found = find(dep)
            if found is not None:
                stack.append(found)
    return sorted(seen.values())


def workspace_view(ws_text: str | None, bot_text: str | None) -> dict | None:
    """The workspace Cargo.toml as it reaches one bot."""
    if ws_text is None:
        return None
    ws = tomllib.loads(ws_text)
    bot = tomllib.loads(bot_text) if bot_text else {}
    used = set()
    for section in ("dependencies", "build-dependencies", "dev-dependencies"):
        used.update(bot.get(section, {}).keys())
    workspace = dict(ws.get("workspace", {}))
    workspace.pop("members", None)
    workspace.pop("exclude", None)
    deps = workspace.pop("dependencies", {})
    workspace["dependencies"] = {k: v for k, v in deps.items() if k in used}
    return {**ws, "workspace": workspace}


def changed_since(root: Path, base: str, head: str, directory: str) -> bool:
    own = git(root, "diff", "--name-only", base, head, "--", f"sources/{directory}", ":(exclude,glob)**/*.md")
    if own.strip():
        return True
    toolchain = "sources/rust-toolchain.toml"
    if show(root, base, toolchain) != show(root, head, toolchain):
        return True
    bot_manifest = f"sources/{directory}/Cargo.toml"
    if workspace_view(show(root, base, "sources/Cargo.toml"), show(root, base, bot_manifest)) != workspace_view(
        show(root, head, "sources/Cargo.toml"), show(root, head, bot_manifest)
    ):
        return True
    crate = tomllib.loads(show(root, head, bot_manifest) or "").get("package", {}).get("name", directory)
    return lock_closure(show(root, base, "sources/Cargo.lock"), crate) != lock_closure(
        show(root, head, "sources/Cargo.lock"), crate
    )


def next_patch(version: str) -> str:
    m = VERSION.match(version)
    return f"{m[1]}.{m[2]}.{int(m[3]) + 1}"


def main() -> int:
    root = Path(sys.argv[1])
    stable = json.loads(Path(sys.argv[2]).read_text())
    run_number = int(sys.argv[3])
    head = git(root, "rev-parse", "HEAD").strip()
    stable_dirs = {b["dir"] for b in stable["bots"]}

    dev, notes = [], []
    for bot in stable["bots"]:
        previous = next(
            (t for t, v in release_tags(root, bot["dir"]) if not is_dev(v) and t != bot["tag"]),
            "",
        )
        m = tomllib.loads((root / "sources" / bot["dir"] / "zaun-bot.toml").read_text())
        notes.append({**bot, "previous": previous, "channel": "stable", "description": m.get("description", "")})

    for manifest in sorted((root / "sources").glob("*/zaun-bot.toml")):
        directory = manifest.parent.name
        if directory in stable_dirs:
            continue
        m = tomllib.loads(manifest.read_text())
        app_id, version, name = m.get("app_id", ""), m.get("version", ""), m.get("name", directory)
        if not (DIR.match(directory) and VERSION.match(version) and app_id):
            continue  # release_plan.py already refuses it
        tags = release_tags(root, directory)
        if tags and not changed_since(root, tags[0][0], head, directory):
            continue
        releases = root / "bots" / app_id / "releases.toml"
        rows = tomllib.loads(releases.read_text()).get("release", []) if releases.is_file() else []
        core = version.split("-")[0]
        released = any(r.get("version") == version for r in rows)
        dev_version = f"{next_patch(core) if released else core}-dev.{run_number}"
        previous = next((t for t, v in tags if not is_dev(v)), "")
        entry = {
            "dir": directory,
            "app_id": app_id,
            "name": name,
            "version": dev_version,
            "tag": f"{directory}-v{dev_version}",
            "since": tags[0][0] if tags else "",
            "description": m.get("description", ""),
        }
        dev.append(entry)
        notes.append({**entry, "previous": previous, "channel": "dev"})

    print(json.dumps({"dev": dev, "notes": notes}))
    return 0


if __name__ == "__main__":
    sys.exit(main())
