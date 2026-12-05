# Zaun Official Bots

A Zaun bot registry (official). It lists bots and their releases, and publishes a
signed catalog that Zaun hosts, the Zaun app and the marketplace read.

- Signed catalog: https://zaunchat.github.io/official-bots/catalog.json
- To publish a bot, read [CONTRIBUTING.md](CONTRIBUTING.md).
- To report a security problem, read [SECURITY.md](SECURITY.md).

## What is here

```
registry.toml              this registry's name, key and policy
publishers/<handle>.toml   publishers: maintainers, keys and namespaces
bots/<app_id>/             a bot's listing, release rows, README and pictures
advisories/                yanks, delistings and revoked keys
collections/               lists picked by the maintainers
```

Bot source code is not stored here. Each listing links to its source repository, and each
release names the commit it was built from. Packages are copied into this repository's
GitHub releases when they are published.

## How it works

1. A publisher opens a pull request that adds a release row.
2. The `zaun-registry/validate` check fetches the package, verifies its signature and
   manifest, and checks who may make the change.
3. A maintainer reviews and merges it.
4. The publish workflow re-hosts the package, signs a new `catalog.json` and deploys it to
   GitHub Pages. It also re-signs the catalog every week so it never expires.

A listing here is not a security audit. Read a bot's permissions before you install it.

## How CI gets zreg

Both workflows call reusable workflows from zaun-registry, pinned to one commit. They run
`zreg` as a released binary, pinned by its SHA-256 in `.github/workflows/validate.yml` and
`publish.yml`. They never build it from source. The pull request check may not use a cache,
because a cache shared with pull request runs can be poisoned, and building zreg without one
takes many minutes. The release itself is built and attested by zaun-registry's own release
workflow. To update zreg, change the commit, `zreg-version` and `zreg-sha256` together.

