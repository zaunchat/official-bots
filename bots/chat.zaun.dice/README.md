# Dice

Random helpers for games and decisions.

| Command | Does |
|---|---|
| `/roll dice: 2d6+1` | rolls dice and shows each die and the total. `d20`, `3d8-2`, `1d6+1d4` all work; empty means one six-sided die |
| `/flip` | heads or tails |
| `/choose options: pizza, tacos, soup` | picks one |
| `/number min: 1 max: 100` | a whole number in that range, both ends included |

Up to 100 dice at once, with 2 to 1000 sides each. The randomness comes from the host.

## What it needs

- **View channel** and **send messages**: to answer the command where it was used.

Nothing else. It reads no messages, stores nothing and reaches nothing outside the community.

## Source

[sources/dice](https://github.com/zaunchat/official-bots/tree/main/sources/dice), MIT OR
Apache-2.0. Problems and ideas:
[issues](https://github.com/zaunchat/official-bots/issues).
