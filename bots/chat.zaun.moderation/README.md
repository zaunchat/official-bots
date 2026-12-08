# Moderation

Warnings that are kept, timeouts, kicks and bans with reasons, `/purge`, and a mod log. It works
alongside the host's own AutoMod, which filters words, links and spam. This bot doesn't filter
anything; it is the moderators' toolkit and their record.

| Command | Who sees it | Does |
|---|---|---|
| `/warn member reason` | can time out members | keeps a numbered warning with its reason, and tells the member |
| `/warnings member` | can time out members | their warnings: number, reason, who gave it, when |
| `/clearwarns member [warning]` | can time out members | clears all of them, or one by number |
| `/timeout member duration [reason]` | can time out members | `10m`, `2h`, `1d`: 1 minute to 28 days |
| `/untimeout member [reason]` | can time out members | lifts a timeout |
| `/kick member [reason]` | can kick members | they can join again with a new invitation |
| `/ban member [reason] [delete_messages]` | can ban members | optionally deletes their messages of the last hour, day or 7 days |
| `/unban member [reason]` | can ban members | suggests recent bans as you type; also takes a member id |
| `/purge count [member]` | can manage messages | deletes the latest 1 to 100 messages in the channel, optionally one member's |
| `/mod-settings …` | the owner | the mod-log channel, escalation, notices, edit and deletion logging |

Every answer is only shown to the moderator who used the command.

## Rank

A moderator can act only on members whose highest role is below their own, as in the app.
Nobody can act on the owner, and nobody can act on themselves. The host checks the bot's own
rank, so the bot also has to sit above the members it acts on.

The owner sets the bot up with `/mod-settings`. Using it once also tells the bot who the owner
is, so the owner can act on anyone.

## Escalation

`/mod-settings escalation warnings: 3 timeout: 1h` times a member out for an hour at every
third warning. Turn it off with `warnings: 0`.

## The mod log

`/mod-settings log-channel channel: #mod-log` turns it on. Keep that channel visible to
moderators only. It records:

- what moderators do through the bot, with who and why;
- bans, unbans and timeouts made by others in the app, with who and why when the host says;
- **edits**, with the text before and after (`/mod-settings log-edits` turns this off). When
  the message is later deleted, the bot takes its text back out of the log entry. It does this
  for the latest 2000 logged edits; older entries lose their text right away;
- **deletions**: who wrote the message and where, never its text (`/mod-settings log-deletes`
  turns this off). The bot can't tell who deleted it. Purges made through the bot show as one
  entry.

## Telling members

Members get a direct message when they are warned, timed out, kicked or banned, with the reason.
Kicked and banned members get it before they go. `/mod-settings notify on: false` turns this
off. Members who turned off messages from bots get nothing.

## Limits

- **Lifting bans.** The host never lets a bot lift a ban made at its own rank, its own bans
  included. A ban made through `/ban` is lifted by the owner, or by a moderator ranked above
  the bot, in the app. `/unban` lifts bans made by moderators ranked below the bot.
- **Owner messages.** `/purge` skips the owner's messages once the bot knows who the owner is.
  The host never lets them be deleted.
- **Members who left.** `/warnings` can't name someone who left, so their warnings can only be
  read while they are a member.

## What it needs

- **View channel**, **send messages**, **embed links**: to write the mod log.
- **Read message history** and **manage messages**: `/purge`.
- **Kick**, **ban** and **time out members**: those commands, and the optional timeout after
  warnings.
- **Read all messages** (`message_content`): only so an edit can be logged with its text before
  and after. Without it, edits are not logged.
- **Members**: to hear about bans, unbans and timeouts made by others.
- **Direct messages**: to tell members why they were warned, timed out, kicked or banned.
- **Storage** (up to 4 MiB): settings, warnings, recent bans, and which log entries quote which
  message.

## Source

[sources/moderation](https://github.com/zaunchat/official-bots/tree/main/sources/moderation),
MIT OR Apache-2.0. Problems and ideas:
[issues](https://github.com/zaunchat/official-bots/issues).
