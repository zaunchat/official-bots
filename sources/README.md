# Official bots: source

The Zaun project's own bots. Each is one crate of this Cargo workspace and one bot of the
official registry:

| Bot | App id | What it does |
|---|---|---|
| [Poll](poll/) | `chat.zaun.poll` | `/poll` with up to ten options as buttons; one vote each, changeable; the asker closes it |
| [Welcome](welcome/) | `chat.zaun.welcome` | greets new members in a channel the owner picks, optionally by direct message |
| [Dice](dice/) | `chat.zaun.dice` | `/roll 2d6+1`, `/flip`, `/choose`, `/number` |
| [Reminders](reminders/) | `chat.zaun.reminders` | `/remind 10m text`, `/reminders` to list and cancel |
| [Counting](counting/) | `chat.zaun.counting` | a counting channel: the next number each, nobody twice in a row; a mistake starts again from 1 |
| [Moderation](moderation/) | `chat.zaun.moderation` | kept warnings with escalation, timeouts, kicks and bans with reasons, `/purge`, a mod log |
| [Quran](quran/) | `chat.zaun.quran` | `/ayah`, `/surah`, `/search`, `/random`, a daily aya, and `/recite` in voice, from quran.com |
| [Tickets](tickets/) | `chat.zaun.tickets` | support tickets as direct messages with the bot, relayed to a private staff channel |

## Build and test

```sh
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace                  # the logic, natively
cd poll && zbot build && zbot check     # one bot, as a component
```

## Release

Releases are automatic. Add a bot here (`sources/<dir>/`, a member of this workspace) and its
listing (`bots/<app_id>/listing.toml`, with an empty `releases.toml`), or raise the `version`
in a bot's `zaun-bot.toml`, and push to `main`. [`release.yml`](../.github/workflows/release.yml)
then, for each bot whose version has no row yet:

1. tests it and builds it with `zbot build` (no secrets in that job);
2. packs, signs and verifies it with `zbot release`, using the **CI publisher key** (the
   `zbot-release` Environment's `ZBOT_SIGNING_KEY`, listed in `publishers/zaun.toml` and on
   `zaun.chat/.well-known/zaun-publisher.txt`), and attests the build;
3. publishes the package as the GitHub release `<dir>-v<version>` of this repository;
4. writes the row with `zbot submit`, which checks the whole registry, pushes it to `main` and
   starts Publish, which puts the release in the signed catalog.

Hosts pin the key of a bot's first install. Dice, Poll, Reminders and Welcome were first
released with the offline official key, so the workflow refuses to sign their updates with the
CI key (the run goes red and says so). Release those by hand with the offline key:

```sh
zbot build poll
zbot release poll --key official-bots.key --source-repo zaunchat/official-bots \
  --source-rev "$(git rev-parse HEAD)" --repo-id 1484110932
gh release create poll-v1.1.0 dist/chat.zaun.poll-1.1.0.zbot --target "$(git rev-parse HEAD)"
zbot submit --registry .. --package dist/chat.zaun.poll-1.1.0.zbot --publisher zaun \
  --url https://github.com/zaunchat/official-bots/releases/download/poll-v1.1.0/chat.zaun.poll-1.1.0.zbot
```

Licensed under either of [Apache-2.0](LICENSE-APACHE) or [MIT](LICENSE-MIT), at your option.
