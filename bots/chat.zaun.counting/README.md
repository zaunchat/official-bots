# Counting

A counting channel, like the counting bots on other chat apps. Members count up together, one
number at a time:

```
1
2
3
```

- Each message is the next number: one more than the last.
- Nobody counts twice in a row. Wait for someone else.
- A wrong number, or counting twice in a row, breaks the streak. The bot says who broke it
  and at what number, and the count starts again from **1**.
- Anything that isn't just a number is deleted, so the channel stays a column of numbers.
  `1,000` and Arabic-Indic digits (`٤٢`) count; `12!`, `12 nice` and `twelve` don't.
- Two people posting the same number at the same moment (within 2 seconds) is not a break:
  the second copy is deleted.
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

- **View channel** and **send messages**: to see the counting channel and say when a streak
  breaks.
- **Manage messages**: to delete what isn't a number in the counting channel. The host never
  lets it delete messages of members ranked above it (the owner, say): those stay.
- **Add reactions**: for the 🎉 on every 1000th number.
- **Read all messages** (`message_content`): to read the numbers. It looks only at the counting
  channel and keeps no message text, only the count, who counted last and their message's id.
  To keep it out of other channels, deny it **View channel** there.
- **Storage** (up to 64 KiB): the count, the best, the milestones and the channel.

Bots can't pin messages yet, so a milestone is not pinned: a moderator can pin it.

## Source

[sources/counting](https://github.com/zaunchat/official-bots/tree/main/sources/counting), MIT
OR Apache-2.0. Problems and ideas:
[issues](https://github.com/zaunchat/official-bots/issues).
