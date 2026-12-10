# Tickets

Support tickets as on Discord's ticket bots: a member presses a button, and the ticket gets
**its own private channel** with your staff.

1. The staff post a panel with `/tickets panel`: one button per kind of ticket (Support,
   Report, Appeal...).
2. A member presses one and says what they need. The bot makes **#ticket-0001** in that kind's
   category. Only the member, that kind's staff and the bot see it.
3. The first message pings the member and the staff, with **Close** and **Claim**. The staff
   claim the ticket, add or remove members, or rename the channel.
4. **Close** (after a confirmation): the members keep reading but no longer write, and the
   channel becomes **#closed-0001**. The staff get **Reopen**, **Transcript** and **Delete**.
5. **Delete** files the transcript (a Markdown file of the conversation) in the log channel,
   and sends it to the opener if you want, then deletes the channel a few seconds later.

## Setting it up

Members who can manage the community:

| Command | Does |
|---|---|
| `/tickets setup [type] [category] [staff-role] [log-channel]` | makes a category for one kind of ticket (Support by default): `@everyone` kept out, the staff role and the bot let in. Or give your own category |
| `/tickets type name: Report [category] [staff-role]` | adds or changes a kind of ticket (up to 5) |
| `/tickets type-remove name` | removes one |
| `/tickets panel [channel] [title] [description] [button-label]` | posts the buttons |
| `/tickets staff-role [role]` | staff for every kind, besides each kind's own role |
| `/tickets log-channel [channel]` | where opens, closes and transcripts go |
| `/tickets naming scheme` | `ticket-0042` or `ticket-<name>` |
| `/tickets limit tickets` | open tickets of one kind per member (1 to 5; 1 by default) |
| `/tickets dm-transcript send` | also send the opener the transcript |
| `/tickets show` | the settings |

The staff are the members with a kind's staff role or the shared one, with a role that gives
Administrator or Manage Channels, and whoever used `/tickets`.

**Zaun's permission rule:** a bot may change the access of roles and members only **below its
own role**. So:

- Move the **Tickets** role above the roles your members have (Community settings → Roles),
  or the bot can't let them into their ticket. It tells the staff in the ticket when that
  happens.
- If your staff role is above the bot's, `/tickets setup` makes the category without it and
  asks you to give the staff role View Channel on the category yourself.

## In a ticket

| Command | Who | Does |
|---|---|---|
| **Close** button, or `/ticket close [reason]` | the ticket's members and the staff | close it |
| **Claim** button, or `/ticket claim` | staff | take it on |
| `/ticket add member` / `/ticket remove member` | staff | let someone in, or take them out |
| `/ticket rename name` | staff | rename the channel |
| **Reopen** button, or `/ticket reopen` | staff | open a closed ticket again |
| **Transcript** button, or `/ticket transcript` | staff | file the transcript now |
| **Delete** button, or `/ticket delete` | staff | delete a closed ticket's channel |

`/ticket open [type] [reason]` opens a ticket from anywhere.

## From Tickets 1.0

1.0 kept each ticket in a direct message with the bot, relayed to a staff channel. On its first
start, 2.0 closes the tickets 1.0 still had open: their members are told by direct message to
open a new one, the staff cards say they closed, and their transcripts go to the log channel.
The staff role, log channel and limit carry over; 1.0's categories become kinds of tickets.
Then run `/tickets setup` (and `/tickets type` for each kind) and post a new panel: 1.0's panel
button still opens a ticket of the first kind.

## Permissions

| Permission | Why |
|---|---|
| View Channel, Send Messages, Embed Links | the panel, the ticket messages and the log entries |
| Attach Files | the transcript file |
| Read Message History | the transcript reads the ticket's channel |
| Manage Channels | makes, renames and deletes the ticket channels and the category |
| Manage Roles | lets each ticket's members in and out (permission overrides) |

It needs zaun-host 0.9.0 or newer (zaun:bot 1.0).

## Source

[sources/tickets](https://github.com/zaunchat/official-bots/tree/main/sources/tickets), MIT OR
Apache-2.0. Problems and ideas:
[issues](https://github.com/zaunchat/official-bots/issues).
