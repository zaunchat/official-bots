# Giveaway

Give something away: members press **Enter**, and the bot draws the winners at random when time
is up.

```
/giveaway start prize: Game key duration: 2d winners: 3
/giveaway start prize: Nitro duration: 1h 30m winners: 1 channel: #events role: @Members
```

1. `/giveaway start` posts the giveaway's card: the prize, when it ends, how many win, who is
   hosting, how many have entered, and an **Enter** button. With `channel`, the card goes there;
   otherwise it is posted where you used the command.
2. Members press **Enter**. Only they see the answer, with a **Leave giveaway** button in case
   they change their mind. The entry count on the card follows within a few seconds.
3. At the deadline the bot draws the winners, uniformly at random among those who entered, each
   at most once. The card changes to **Ended** with the winners, and the bot announces them in
   the channel, mentioning them. If nobody entered, it says so.

Each giveaway has a number (`#3`), shown on its card and in `/giveaway list`.

## Commands

For members who can manage the community. The owner can let another role use `/giveaway` in
the bot's command permissions (Community settings → Bots).

| Command | Does |
|---|---|
| `/giveaway start prize duration winners [channel] [role] [host-can-win]` | starts one |
| `/giveaway end id` | ends it now, and draws and announces the winners |
| `/giveaway reroll id [count]` | draws new winners of an ended giveaway, among those who entered and haven't won it (1 by default) |
| `/giveaway cancel id` | calls a running giveaway off: nobody wins, and its entries are deleted |
| `/giveaway list` | the running giveaways, and those that ended in the last 7 days |

- `duration` is a number and a unit, or several: `30m`, `1h`, `2d`, `1w`, `1d 12h`. From 10
  seconds to 30 days.
- `winners`: 1 to 20. When fewer people entered, all of them win.
- `role`: only members with that role can enter. When the winners are drawn, someone who has
  since lost the role, or left the community, is skipped.
- `host-can-win`: set it to false to keep yourself out of your own giveaway. You can enter it by
  default.
- Bots can't enter.

## Limits

- 20 giveaways running at once in a community.
- 5 000 entries per giveaway.
- A prize of up to 200 characters.
- An ended giveaway can be rerolled for 7 days (the newest 10 are kept); then the bot forgets
  it, along with who entered.

## What it needs

- **View channel**, **send messages** and **embed links**: to post the card (an embed) where you
  ask, update it, and announce the winners.
- **Timers**: to end each giveaway at its deadline, and to update its entry count.
- **Storage** (up to 16 MiB): the running giveaways and who entered them (their ids and names),
  so a restart or an update loses nothing; ended ones for 7 days, for rerolls. A cancelled
  giveaway is deleted at once.

It reads no messages. It knows who entered because they pressed the button.

## Source

[sources/giveaway](https://github.com/zaunchat/official-bots/tree/main/sources/giveaway), MIT
OR Apache-2.0. Problems and ideas:
[issues](https://github.com/zaunchat/official-bots/issues).
