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
| [Tickets](tickets/) | `chat.zaun.tickets` | support tickets: a panel button opens a private channel per ticket with the staff; claim, close, reopen, transcripts (zaun:bot 1.0) |
| [Giveaway](giveaway/) | `chat.zaun.giveaway` | `/giveaway start` with an Enter button; winners drawn at random at the deadline; end early, reroll, cancel, list |
| [Voice rooms](voicerooms/) | `chat.zaun.voicerooms` | join a hub, get a voice room of your own: rename, limit, lock, hide, invite, kick, hand over; it goes once empty (zaun:bot 1.1) |
| [Self-roles](selfroles/) | `chat.zaun.selfroles` | role menus members pick their own roles from: buttons or a select, one or many, a required role and a cap; never hands out powerful roles unless the owner allows (zaun:bot 1.1) |
| [Verify](verify/) | `chat.zaun.verify` | new members pass a check (a button, a code in a picture, a picture pick or a question) before they get the Verified role; tries, cooldowns, optional kick, staff log, stricter during raids (zaun:bot 1.1) |

## How a bot is laid out

Every bot here has the same shape, so they read as examples as much as code. Start from
[Counting](counting/src/):

```
<bot>/
  zaun-bot.toml        what the bot is and what it asks for (permissions, capabilities)
  Cargo.toml
  src/
    lib.rs             the bot's state, its `impl EventHandler` (events and timers, each handed
                       to an event handler) and `impl Framework`, exported as `App<Bot>`
    commands/
      mod.rs           `router()`: every command (and sub-command, button, modal and
                       autocomplete) routed to its handler with zaun-bot's framework
      <command>.rs     one slash command: `NAME`, `definition()` and its handlers
      commands.snap    the definitions the host receives, checked by a test
    events/
      mod.rs           the handlers, and small helpers they share
      <event>.rs       one kind of event (`message_created`, `member_joined`, `timer`, …):
                       `handle()`
    <rules>.rs         the bot's own logic (the game, the poll, the duration parser…), with no
                       host calls, tested natively
    store.rs           what the bot keeps in storage, and under which keys
    text.rs            the bot's longer messages, apart from the logic
```

- **One idea per file.** A command or event file starts with a comment that says, in plain
  words, what it does for members. A reader should find "what happens when someone posts in
  the counting channel" by its file name.
- **`lib.rs` stays short.** State, `impl EventHandler`, `impl Framework`,
  `export_bot!(App<Bot>)`. Handlers take `&mut <Bot>`, the bot's `&Context` and the
  interaction object (`&CommandInteraction`, `&ComponentInteraction`, `&ModalInteraction`),
  answer through it (`cmd.reply(..)`, `update`, `follow_up`) and return `Result`: an `Err` is
  answered to the member, ephemerally, in the bot's own words.
- **Objects and managers before raw calls** (zaun-bot 0.8): `ctx.community().members()`,
  `channels()`, `roles()`, `bans()`; `ChannelHandle` and `channel.messages()`; `message.reply`,
  `delete`, `react`; `member.roles()`, `timeout`, `kick`. `zaun_bot::raw` only for what no
  object covers.
- **The SDK's helpers before the bot's own**: `Permissions`, `kv::Store`, `text`, `time`,
  `duration`, `Rng`, typed option reads. A bot keeps its own where the helper would change what
  members see (a text, a stored key) and says why beside it.
- **Logic without host calls** lives in its own module and carries the tests (`cargo test`
  runs natively; host calls only exist inside a host).
- Buttons, select menus and modals go in `components/` (one file per kind of component, named
  by its `custom_id` prefix) when a bot has them; autocomplete goes beside its command.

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
2. packs, signs and verifies it with `zbot release`, and attests the build. A bot's first
   release is signed with the **CI publisher key** (the `zbot-release` Environment's
   `ZBOT_SIGNING_KEY`); every later release with the key of the bot's previous release;
3. publishes the package as the GitHub release `<dir>-v<version>` of this repository;
4. writes the row with `zbot submit`, which checks the whole registry, pushes it to `main` and
   starts Publish, which puts the release in the signed catalog.

No bot is signed by hand. Hosts pin the key of a bot's first install and refuse an update
signed by another key (the catalog marks such a release `key_changed`, and it can only be
installed anew, losing the bot's storage), so a bot keeps its key for good. Dice, Poll,
Reminders and Welcome were first released with the **official publisher key**, so the
Environment holds it too, as `ZBOT_OFFICIAL_SIGNING_KEY`, and the workflow signs their releases
with it. Both keys are listed in `publishers/zaun.toml` and on
`zaun.chat/.well-known/zaun-publisher.txt`. A bot whose key the Environment lacks is refused
(the run goes red and names the secret); the other bots still release. To give the
Environment a key, from a checkout of this repository:

```sh
gh secret set ZBOT_OFFICIAL_SIGNING_KEY --env zbot-release < official-bots.key
gh workflow run release.yml --ref main
```

Each release gets notes written by Workers AI from the bot's commits since its previous release
(a plain list of the commits when no model answers), so write commit messages for the people
who run the bot.

### Dev builds

A push to `main` that changes a bot's build inputs (its directory, or the parts of the
workspace that reach it) without raising its version gets a **dev build**: the GitHub
prerelease `<dir>-v<next patch>-dev.<run number>`, holding the component `zbot build` made
(after the bot's tests passed) and its SHA-256. Dev builds are **unsigned and never in the
catalog**: no key signs them, nothing submits them, and Publish lists only `releases.toml` rows.
They are for trying a change before it is released. The newest 5 of each bot are kept.

Licensed under either of [Apache-2.0](LICENSE-APACHE) or [MIT](LICENSE-MIT), at your option.
