#!/usr/bin/env python3
"""Which bots in sources/ need a release: the plan for .github/workflows/release.yml.

A bot needs one when sources/<dir>/zaun-bot.toml names a version that bots/<app_id>/
releases.toml has no row for, and bots/<app_id>/listing.toml exists (a bot is listed before
it is released). A bot whose previous release was signed by another key is refused: hosts pin
the key of the first install, so moving a bot to the CI key is a key transition, made by hand.

Usage: release_plan.py REPO_ROOT CI_KEY_ID
Prints one JSON object: {"bots": [...], "refused": [...]}. Reads files only.
"""

import json
import re
import sys
import tomllib
from pathlib import Path

APP_ID = re.compile(r"^[a-z0-9-]+(\.[a-z0-9-]+)+$")
VERSION = re.compile(r"^(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)(-[0-9A-Za-z.-]+)?$")
DIR = re.compile(r"^[a-z0-9][a-z0-9-]*$")


def main() -> int:
    root = Path(sys.argv[1])
    ci_key = sys.argv[2]
    bots, refused = [], []
    for manifest in sorted((root / "sources").glob("*/zaun-bot.toml")):
        directory = manifest.parent.name
        m = tomllib.loads(manifest.read_text())
        app_id, version, name = m.get("app_id", ""), m.get("version", ""), m.get("name", "")
        if not (DIR.match(directory) and APP_ID.match(app_id) and VERSION.match(version)):
            refused.append(f"sources/{directory}: unexpected directory, app_id or version")
            continue
        listing = root / "bots" / app_id
        if not (listing / "listing.toml").is_file():
            print(f"::notice::{app_id} has no bots/{app_id}/listing.toml yet; not released", file=sys.stderr)
            continue
        releases_file = listing / "releases.toml"
        rows = tomllib.loads(releases_file.read_text()).get("release", []) if releases_file.is_file() else []
        if any(r.get("version") == version for r in rows):
            continue
        if rows and rows[-1].get("key") != ci_key:
            refused.append(
                f"{app_id} {version}: its releases are signed by key {rows[-1].get('key')}, not the CI key "
                f"{ci_key}. Sign it with that key by hand (sources/README.md), or move it to the CI key "
                "with a key transition."
            )
            continue
        bots.append(
            {
                "dir": directory,
                "app_id": app_id,
                "version": version,
                "name": name,
                "tag": f"{directory}-v{version}",
            }
        )
    print(json.dumps({"bots": bots, "refused": refused}))
    return 0


if __name__ == "__main__":
    sys.exit(main())
