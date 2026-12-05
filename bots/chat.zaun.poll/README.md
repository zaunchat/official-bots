# Poll

Ask a question and let members vote with buttons.

```
/poll question: Where should we eat? options: pizza, tacos, soup
```

- Up to 10 options, separated by commas (or `|` when an option has a comma in it). Leave
  `options` empty for a Yes / No poll.
- Each member has one vote. Click another option to move it, or click your option again to
  take it back.
- The counts and bars update in place as people vote.
- Whoever asked closes the poll with **Close poll**. The final result stays in the channel,
  with the winner marked.

## What it needs

- **View channel** and **send messages**: to post the poll where `/poll` is used and update it.
- **Embed links**: the poll is an embed with a bar for each option.
- **Storage** (up to 4 MiB): open polls and their votes, so a restart or an update loses
  nothing. A closed poll's data is deleted.

It reads no messages and sees no members beyond who clicked.

## Source

[sources/poll](https://github.com/zaunchat/official-bots/tree/main/sources/poll), MIT OR
Apache-2.0. Problems and ideas:
[issues](https://github.com/zaunchat/official-bots/issues).
