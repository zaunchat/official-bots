# Tickets

Support tickets: a member asks for help, and your staff answer privately.

Bots can't create channels or choose who sees one, so a ticket here is not a channel. It is a
**direct message between the member and the bot**, relayed to one **staff channel**:

1. A member presses **Open a ticket** on the panel, picks a category if you set some, and says
   what they need. The bot opens ticket **#0001** in their direct messages and posts its card in
   the staff channel. A staff role can be mentioned.
2. Whatever the member writes in that direct message is copied to the staff channel.
3. A staff member answers by **replying** to the ticket's card, or to one of the member's
   copied messages; the answer goes to the member. `/ticket reply` does the same. Other messages
   in the staff channel aren't passed on, so the staff can talk among themselves there.
4. A 📨 on a message means it was passed on.
5. The member or the staff close the ticket. Everyone in it is told, and the transcript goes to
   the log channel as a text file. Then the bot deletes everything it kept about the ticket.

Only the members in a ticket and whoever can see the staff channel read it. **Whoever can see
the staff channel is the staff**: keep it private.

## Setting it up

Members who can manage the community:

| Command | Does |
|---|---|
| `/tickets staff-channel channel: #tickets` | where tickets are worked on |
| `/tickets panel channel: #help [title] [text]` | posts the Open a ticket button |
| `/tickets log-channel [channel]` | logs opens, claims and closes, with transcripts (empty: no log, no transcripts) |
| `/tickets staff-role [role]` | a role mentioned on each new ticket (the role must allow mentions) |
| `/tickets limit tickets: 1` | how many open tickets a member may have (1 to 3; 1 by default) |
| `/tickets categories list: Support, Report, Appeal` | categories to pick from (up to 10; empty: none) |
| `/tickets show` | the settings |

## Working on tickets

In the staff channel, anyone there can do these:

| Command | Does |
|---|---|
| **Claim** button, or `/ticket claim number` | take a ticket on; the member is told who is looking after it |
| replying to the card, or `/ticket reply number text` | answer the members |
| `/ticket add number member` / `/ticket remove number member` | bring someone else in (they talk from their own direct messages), or take them out |
| **Close** button, or `/ticket close [number] [reason]` | close it |
| `/ticket list` | the open tickets |

Members use `/ticket close` (or the **Close ticket** button in their direct message) and
`/ticket list` for their own tickets. With more than one open ticket, a member's message goes to
the newest one, unless they reply to a message from another.

## Limits

- Files are not passed on: the other side sees a note with the file's name.
- If the member deletes a message, it is also deleted from the other side and from the
  transcript.
- The host lets a bot send at most 5 messages an hour into a direct message where the member
  has not written yet. If a member hasn't written in their ticket, ask them to answer. If an
  answer can't be delivered, the bot replies in the staff channel and says so.
- Members who turned off messages from bots can't open a ticket. They are told how to turn
  them on.

## What it needs

- **View channel**, **send messages**, **embed links**: the panel, the cards and the log.
- **Attach files** and the **attachments** capability: the transcript file.
- **Add reactions**: the 📨.
- **Direct messages**: each ticket is one.
- **Storage** (up to 8 MiB): the settings and the open tickets. A closed ticket is deleted.

It does not read all messages. It gets direct messages to it, and replies to its own messages,
whole. Everything else in the staff channel reaches it without text.

## Source

[sources/tickets](https://github.com/zaunchat/official-bots/tree/main/sources/tickets), MIT OR
Apache-2.0. Problems and ideas:
[issues](https://github.com/zaunchat/official-bots/issues).
