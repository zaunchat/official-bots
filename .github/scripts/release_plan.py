#!/usr/bin/env python3
"""Which bots in sources/ need a release: the plan for .github/workflows/release.yml.

A bot needs one when sources/<dir>/zaun-bot.toml names a version that bots/<app_id>/
releases.toml has no row for, and bots/<app_id>/listing.toml exists (a bot is listed before
it is released).

Each release is signed with the key of the bot's previous release, and a bot's first release
with the CI key. Hosts pin the key of a bot's first install and refuse an update signed by
another (the catalog marks it key_changed, and it can only be installed anew), so a bot never
changes key here. A bot whose key this run does not hold is refused.

Usage: release_plan.py REPO_ROOT CI_KEY_ID [HELD_KEY_ID ...]
CI_KEY_ID is the key for first releases; it and each HELD_KEY_ID are the keys this run can
sign with. Prints one JSON object: {"bots": [...], "refused": [...]}; each bot names its "key".
Reads files only.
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
    held = {ci_key, *sys.argv[3:]}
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
        key = rows[-1].get("key", "") if rows else ci_key
        if key not in held:
            refused.append(
                f"{app_id} {version}: its releases are signed by key {key}, which this run does not "
                "hold. Add that key to the zbot-release Environment (sources/README.md#release) and "
                "run Release again."
            )
            continue
        bots.append(
            {
                "dir": directory,
                "app_id": app_id,
                "version": version,
                "name": name,
                "tag": f"{directory}-v{version}",
                "key": key,
            }
        )
    print(json.dumps({"bots": bots, "refused": refused}))
    return 0


if __name__ == "__main__":
    sys.exit(main())
