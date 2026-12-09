"""Checks that every merged release row is in the live catalog.

For each bots/<app_id>/releases.toml, every row's version must be listed in the bot's
history file next to the live catalog (history/<app_id>.json), which holds every release the
catalog published, yanked ones included. Publish leaves out a row it cannot stage or verify
(for example a package built for a world the pinned zreg does not accept) with only a
warning; this check makes that a failure. It reads public files only and verifies nothing:
clients verify the signatures.

Usage: python3 -I catalog_check.py [REPO_DIR]. Exit 1 when a row is missing; retries while
GitHub Pages still serves the previous deploy (CATALOG_CHECK_TRIES, default 10, a minute
apart).
"""

import json
import os
import sys
import time
import tomllib
import urllib.error
import urllib.request

MAX_BYTES = 16 << 20


def fetch_json(url):
    req = urllib.request.Request(url, headers={"Cache-Control": "no-cache"})
    try:
        with urllib.request.urlopen(req, timeout=30) as res:
            return json.loads(res.read(MAX_BYTES + 1)[:MAX_BYTES])
    except urllib.error.HTTPError as e:
        if e.code == 404:
            return None
        raise


def merged(repo):
    out = {}
    bots = os.path.join(repo, "bots")
    for app_id in sorted(os.listdir(bots)):
        path = os.path.join(bots, app_id, "releases.toml")
        if not os.path.isfile(path):
            continue
        with open(path, "rb") as f:
            rows = tomllib.load(f).get("release", [])
        out[app_id] = [r["version"] for r in rows]
    return out


def missing(repo, base):
    gone = []
    for app_id, versions in merged(repo).items():
        history = fetch_json(f"{base}history/{app_id}.json") or {}
        listed = {r.get("version") for r in history.get("releases", [])}
        gone += [f"{app_id}@{v}" for v in versions if v not in listed]
    return gone


def main():
    repo = sys.argv[1] if len(sys.argv) > 1 else "."
    with open(os.path.join(repo, "registry.toml"), "rb") as f:
        catalog_url = tomllib.load(f)["catalog_url"]
    base = catalog_url.rsplit("/", 1)[0] + "/"
    tries = int(os.environ.get("CATALOG_CHECK_TRIES", "10"))
    for attempt in range(1, tries + 1):
        gone = missing(repo, base)
        if not gone:
            print(f"Every merged release is in {catalog_url}.")
            return 0
        if attempt < tries:
            print(f"{len(gone)} release(s) not listed yet; trying again in a minute.")
            time.sleep(60)
    for tag in gone:
        print(f"::error title=Release not in the catalog::{tag} is merged in releases.toml "
              "but the live catalog does not list it. See the Publish run's stage summary.")
    return 1


if __name__ == "__main__":
    sys.exit(main())
