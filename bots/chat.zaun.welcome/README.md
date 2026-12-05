# Welcome

Greets every new member in a channel you pick, with your own message, and optionally by
direct message too. Bots are never welcomed.

Set it up with `/welcome` (only members who can manage the community see it):

| Command | Does |
|---|---|
| `/welcome channel` | welcome new members in the channel you pick |
| `/welcome message` | write the welcome; `{member}` mentions them, `{name}` is their name |
| `/welcome dm` | also send this direct message; leave it empty to stop |
| `/welcome show` | show the settings |
| `/welcome test` | welcome yourself, to see how it looks |
| `/welcome off` | stop welcoming (your message is kept) |

Until you write one, the message is "Welcome, {member}! 👋 Glad you're here."

## What it needs

- **View channel** and **send messages**: to post the welcome in the channel you picked.
- **Members**: to learn when someone joins.
- **Direct messages**: only for the optional welcome DM. Members who turned off messages from
  bots are left alone.
- **Storage** (64 KiB): the welcome settings.

## Source

[sources/welcome](https://github.com/zaunchat/official-bots/tree/main/sources/welcome), MIT OR
Apache-2.0. Problems and ideas:
[issues](https://github.com/zaunchat/official-bots/issues).
