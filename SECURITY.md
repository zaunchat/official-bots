# Security

## Reporting a problem

Report security problems privately. Use "Report a vulnerability" on this repository's
Security tab:
https://github.com/zaunchat/official-bots/security/advisories/new

Please do not open a public issue for:

- a bot that steals data, abuses its permissions or hides what it does;
- a publisher key that leaked or may have leaked;
- a way to get a change past this registry's checks.

Problems in `zreg`, `zbot` or the registry rules themselves belong to the zaun-registry and
zaun-bot repositories. Report them privately there.

We aim to answer within a week. We may ask you to keep the report private until a fix or an
advisory is out.

## What maintainers can do

- **Yank** a release: hosts stop offering it as an update.
- **Delist** a bot with an advisory: it leaves the catalog.
- **Revoke** a publisher key: it is listed in the catalog's revoked keys. Releases it signed
  are never offered as the latest, and hosts refuse to install them. A server already running
  one shows a warning.

The registry cannot turn off a bot on any server. Each server's operator decides. Hosts show
advisories when they check for updates.

## If your publisher key is compromised

1. Report it privately, as above, at once.
2. Make a new key with `zbot keygen`.
3. In one pull request to your publisher file, set the old key's `status` to `"revoked"`
   with `revoked = "<date>"`, and add the new key. A maintainer publishes an advisory that
   lists the revoked key. Hosts see both on their next update check, and refuse to install any
   release the old key signed.
4. After it merges, release again, signed with the new key. The pull request needs the
   `key-transition` label from a maintainer.
5. Every server that installed your bot must reinstall it. Hosts trust the key they first
   installed, so a new key is a new install.

If you only lost the key, mark it `"retired"` instead of `"revoked"`. A key's status only
moves forward: active, then retired, then revoked.

## The registry key

The key that signs this registry's catalog lives only in the `publish` Environment of this
repository, which only the main branch can use. If it leaks, the registry makes a new key,
and every client and host must change its configuration to the new one.
