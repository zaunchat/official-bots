# Counting

A counting channel, like the counting bots on other chat apps. Members count up one number at
a time, together or alone:

```
1
2
3
```

- Each message is the next number: one more than the last. You may post several in a row.
- Only correct numbers stay. A wrong number is deleted and the count goes on: the bot says
  what comes next, and that notice is deleted again after 8 seconds. Nobody can break the
  count by posting nonsense; only a moderator resets it.
- Anything that isn't just a number is deleted too, so the channel stays a column of
  numbers. `1,000` and Arabic-Indic digits (`٤٢`) count; `12!`, `12 nice` and `twelve` don't.
- The same number posted twice within 2 seconds (two people at once, or one person sending
  twice) is not a break: the copy is deleted.
- Every 1000th number gets a 🎉 and is remembered as a milestone. It is the only reaction the
  bot makes.

| Command | Who | Does |
|---|---|---|
| `/counting status` | everyone | the current count, the next number, the best, the latest milestones and who counted last |
| `/counting-admin set-channel channel: #counting` | moderators | count in that channel (the count moves with it) |
| `/counting-admin reset` | moderators | start again from 1 (the best is kept) |
| `/counting-admin set-count count: 41` | moderators | set the count by hand, to repair it; the next number is 42 |
| `/counting-admin off` | moderators | stop counting; the count and the best are kept |

Moderators are members who can manage messages. The count, the best and the channel survive
restarts and updates.

**Edits and deletions.** If someone edits or deletes the message that holds the current
count, the bot says so in the channel, and the count does not change: the next number is still
one more. Deleting your number doesn't let you count again right away either.

## What it needs

- **View channel** and **send messages**: to see the counting channel and say what comes next
  after a wrong number.
- **Manage messages**: to delete wrong numbers and what isn't a number in the counting
  channel. The host never lets it delete messages of members ranked above it (the owner, say):
  those stay.
- **Add reactions**: for the 🎉 on every 1000th number.
- **Read all messages** (`message_content`): to read the numbers. It looks only at the counting
  channel and keeps no message text, only the count, who counted last and their message's id.
  To keep it out of other channels, deny it **View channel** there.
- **Timers**: to delete its own notices a few seconds after posting them.
- **Storage** (up to 64 KiB): the count, the best, the milestones, the channel, and the ids of
  its notices until they are deleted.

Bots can't pin messages yet, so a milestone is not pinned: a moderator can pin it.

## Source

[sources/counting](https://github.com/zaunchat/official-bots/tree/main/sources/counting), MIT
OR Apache-2.0. Problems and ideas:
[issues](https://github.com/zaunchat/official-bots/issues).
