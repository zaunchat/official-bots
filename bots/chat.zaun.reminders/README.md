# Reminders

Ask to be reminded of something, and get pinged in the same channel when it is due.

```
/remind when: 10m text: take the pizza out
/remind when: 1d 2h text: send the report
```

- `when` is a number and a unit, or several: `90s`, `10m`, `2h`, `1d`, `1w`, `1h 30m`,
  `2 days 3 hours`. From 10 seconds to 365 days.
- `/reminders` lists yours (only you see the list) and cancels one with the menu below it.
- Up to 25 waiting reminders per member.
- Reminders are stored, so they survive restarts and updates. One that came due while the bot
  was stopped is sent as soon as it is back, marked as late.

## What it needs

- **View channel** and **send messages**: to post the reminder where it was set. It
  mentions only the person who set it.
- **Timers**: to wake up when a reminder is due.
- **Storage** (up to 4 MiB): who set each reminder, where, what and when. A reminder is deleted
  once it is sent or cancelled.

## Source

[sources/reminders](https://github.com/zaunchat/official-bots/tree/main/sources/reminders), MIT
OR Apache-2.0. Problems and ideas:
[issues](https://github.com/zaunchat/official-bots/issues).
