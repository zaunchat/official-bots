# Verify

New members pass a short check before they get your **Verified** role, and with it the rest of
the community.

1. `/verify setup channel: #welcome` makes a **Verified** role (or takes one you pick) and posts
   a panel there with **Verify** and **Another kind of challenge**.
2. `/verify lock channel:` on each channel you want to keep for verified members: `@everyone`
   no longer sees it, the Verified role does (and so does the bot, to keep managing it).
   `/verify unlock` undoes it. The panel's channel stays open to everyone.
3. A new member presses **Verify**, passes the check, and gets the role. Only they see how it
   went.

## The checks

| Challenge | What the member does |
|---|---|
| A button press | presses **Verify**; nothing more |
| A code in a picture | types the letters and digits of a picture the bot draws itself (tilted, warped, with lines and specks) |
| Picking the named picture | presses the named one among five (each button shows the picture and its word) |
| Answering your question | answers your question in a form; you list the accepted answers |

**Another kind of challenge** never uses a picture: it asks your question if you set one, or
else the picture pick, whose buttons a screen reader reads out. It stays open in raid mode.

The picture can't be shown privately (a private answer carries no files), so it is posted in
the panel's channel addressed to the member, with an **Enter the code** button only they can
use. The code works for that member only, and the picture is deleted as soon as they answer,
run out of tries or the time is up.

## Setting it up

Members who can manage roles:

| Command | Does |
|---|---|
| `/verify setup channel [role] [create-role] [challenge]` | the role and the panel |
| `/verify lock channel` / `/verify unlock channel` | keeps a channel for verified members, or opens it again |
| `/verify challenge kind` | what **Verify** asks for |
| `/verify question question answers` | your question and its accepted answers, separated by commas (capitals and extra spaces don't matter) |
| `/verify limits [attempts] [cooldown] [expires]` | tries before a cooldown (3), the cooldown (10 minutes), the time to answer (5 minutes) |
| `/verify kick minutes` | kicks members still unverified that long after joining (off by default; 0 turns it off). They may join again |
| `/verify log [channel]` | the staff log: verified, out of tries, kicked, raid mode on and off |
| `/verify raid joins [window] [duration]` | how many joins within how many seconds count as a raid (10 in 60), and how long raid mode lasts (30 minutes); 0 turns detection off |
| `/verify status` | how it is set up |
| `/verify panel [channel]` | posts the panel again |

The role you pick must be below the bot's own role, not a bot's role, and must not carry powers
nobody should get by passing a check (Administrator, managing anything, kicking, banning,
mentioning everyone and the like): the bot refuses it.

## Raids

The bot counts joins itself. When many arrive at once, raid mode starts and the staff log says
so: **Verify** asks everyone for the picture code (six characters instead of five), the picture
pick shows ten pictures instead of five, and members get at most two tries before the cooldown.
**Another kind of challenge** stays open. Raid mode ends once joins calm down, and survives a
restart of the bot.

The host has its own raid alert, but it reaches only members who can manage safety settings
(admission and lockdowns), which is more than this bot should hold, so it doesn't ask for it.

## What it keeps

The settings; each member's open challenge (its answer and when it expires) and failed tries,
until they verify, leave or it expires; when raid mode ends; and, with kicks on, each new
member's id and when the time to verify runs out. Nothing else about members: no names, nothing
they typed.

## Permissions

- **See channels, send messages, embed links:** the panel and the staff log.
- **Attach files:** the picture challenge.
- **Manage roles:** gives the Verified role, makes it, and locks channels.
- **Kick members:** only used when you turn on `/verify kick`.
- Capabilities: **members** (joins and leaves, reading a member before a kick, and its own
  roles), **attachments** (the picture), **timers** (kicks and the cleanup), **storage**.
