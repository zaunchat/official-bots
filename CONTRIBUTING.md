# Contributing to Zaun Official Bots

This is the official Zaun bot registry. It lists bots made and maintained by the Zaun
project. Only the core team merges here.

If you want to publish your own bot, submit it to the community registry instead. Its
CONTRIBUTING file explains how.

## Who can change what

- Core team members open pull requests for official bots. Each one needs an approval from
  another core team member after its last push.
- App ids under `chat.zaun.` and `org.zaun.` belong to this registry only.
- Bot source code stays in its own repository. This repository holds listings and release
  rows.

## Releasing an official bot

1. Release the bot from its repository: `zbot release`, or the `build-bot.yml` reusable
   workflow on a version tag. Signing uses the bot's publisher key, never the registry key.
2. Run `zbot submit --registry . --package <file> --url <release asset url> --publisher <handle>`
   from a branch of this repository.
3. Fill in any `TODO(zbot)` lines, then run the same `zbot submit` again, and
   `zreg validate --repo .`, which also checks the README rules.
4. Open a pull request with one bot. The `zaun-registry/validate` check must pass.

After the merge, the publish workflow re-hosts the package and signs a new catalog. The
community registry refuses any app id this catalog lists.

## Updates and withdrawals

Add a new release row with a higher version. Never edit an existing row. To withdraw a
version, set `yanked = "<reason>"` on its row. To remove a bot, publish an advisory that
delists it.

## Security

Report security problems privately, as described in [SECURITY.md](SECURITY.md).
