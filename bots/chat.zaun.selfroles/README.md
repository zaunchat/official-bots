# Self-roles

Role menus members pick their own roles from: colors, pronouns, notifications, games. A menu is
a message listing its roles, with a **button** per role, a **select menu**, or both.

```
/roles menu create title: Colors mode: single
/roles menu add menu: 1 role: @Blue emoji: 🔵 description: The calm ones
/roles menu add menu: 1 role: @Red emoji: 🔴
```

1. `/roles menu create` posts an empty menu here, or in the channel you pick. It has a number
   (`#1`), shown at its foot and in `/roles menu list`.
2. `/roles menu add` puts a role on it, with an optional label, emoji and description. The menu
   message changes at once.
3. Members press a role's button or pick in the select. Only they see the answer: "Added
   **Blue**, removed **Red**."

## Modes

| Mode | A button | The select |
|---|---|---|
| `multiple` (default) | gives the role, or takes it back if they have it | what they pick is what they keep from this menu |
| `single` | gives the role and takes the menu's other roles away | one pick |
| `add-only` | gives the role; never takes it back | gives what they pick |
| `remove-only` | takes the role away if they have it | takes away what they pick |

A menu can also need a role (`required-role`: only members with it may use the menu) and cap how
many of its roles one member holds (`max`).

## Commands

For members who can manage roles. The owner can let another role use `/roles` in the bot's
command permissions (Community settings → Bots).

| Command | Does |
|---|---|
| `/roles menu create title [description] [mode] [style] [required-role] [max] [channel]` | posts a new menu; `style` is buttons, select or both |
| `/roles menu add menu role [label] [emoji] [description]` | adds a role, or changes how it shows |
| `/roles menu remove menu role` | takes a role off the menu (members keep it) |
| `/roles menu edit menu [title] [description] [mode] [style] [required-role] [max] [clear]` | changes the menu; `clear` takes the description, required role or maximum off |
| `/roles menu delete menu` | deletes the menu and its message (members keep their roles) |
| `/roles menu list` | every menu |
| `/roles menu repost menu [channel]` | posts it again (its old message is deleted): for a deleted message, or to move it |
| `/roles allow-dangerous role` | **owner only**: lets menus hand out a role with powerful permissions |
| `/roles disallow-dangerous role` | **owner only**: takes that back |

## Which roles it hands out

The bot never gives:

- `@everyone`, or a bot's own role;
- a role at or above its own role in the role list (move the bot's role above the roles you
  want on menus);
- a role with powerful permissions: Administrator, managing the community, channels, roles,
  invites, emoji, nicknames, messages, threads, bots, reports or safety, the audit log,
  kicking, banning, timing out, approving members, mentioning everyone, pinning, keeping files,
  or muting, deafening and moving members in voice. Only the community owner can allow such a
  role, with `/roles allow-dangerous`.

Each role is checked when it is added and again whenever someone picks it, so a role that
gains a powerful permission or moves above the bot later is refused, and the member reads why.

A deleted role comes off every menu, and a renamed one shows its new name. Menus are kept, so
their buttons keep working after a restart or an update.

## Limits

- 50 menus per community.
- 25 roles per menu with buttons or a select; 20 when it shows both.

## What it needs

- **View channel**, **send messages** and **embed links**: to post each menu (an embed with
  buttons or a select) and edit it when it changes.
- **Manage roles**: to give and take the roles members pick, only below its own role.
- **Storage** (up to 1 MiB): the menus and the powerful roles the owner allowed. Nothing about
  members: what they picked is their roles.
