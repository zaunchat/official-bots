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

A release is built from a commit on `main`, signed with the official publisher key (kept
offline), and uploaded as the release `<bot>-v<version>` of this repository:

```sh
zbot build poll
zbot release poll --key official-bots.key --source-repo zaunchat/official-bots \
  --source-rev "$(git rev-parse HEAD)" --repo-id 1484110932
gh release create poll-v1.0.0 dist/chat.zaun.poll-1.0.0.zbot --target "$(git rev-parse HEAD)"
```

Then `zbot submit` writes the release row into `bots/<app_id>/`, and the change goes through a
pull request like any other.

Licensed under either of [Apache-2.0](LICENSE-APACHE) or [MIT](LICENSE-MIT), at your option.
