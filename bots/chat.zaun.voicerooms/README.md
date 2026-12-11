# Voice rooms

"Join to create" voice channels: a member joins a **hub**, and the bot makes them **a voice room
of their own**, named after them, and moves them into it. The room is theirs to change, and it
goes away once everyone has left.

1. The staff make a voice channel a hub with `/voicerooms hub-add` (for example **➕ New room**),
   and pick the category rooms go in.
2. A member joins the hub. The bot makes **Sam's room** in that category and moves Sam there.
   If it may not move them (their role is above the bot's), it keeps the room for them for a
   minute and says so in the notice channel, if you set one.
3. Sam changes the room with `/room` or `/room panel` (buttons, shown only to Sam): rename it,
   set a user limit, lock it, hide it, invite or kick someone, or hand it to someone in it.
4. When Sam leaves, the room goes to whoever has been in it longest. When the last person
   leaves, the room is deleted after a short grace (30 seconds by default).

Each member owns one room at a time; joining the hub again takes them back to it. Between two
new rooms a member waits a minute (you can change that).

## Setting it up

Members who can manage channels:

| Command | Does |
|---|---|
| `/voicerooms hub-add channel [category] [template] [limit]` | makes a voice channel a hub (up to 10), with the category its rooms go in (the hub's own if empty), how they are named (`{name}'s room`, `{name}` is the member's name) and the user limit they start with |
| `/voicerooms hub-remove channel` | stops a hub; rooms already made stay until they empty |
| `/voicerooms settings [template] [empty-seconds] [wait-seconds] [cooldown-seconds] [notice-channel] [no-notice]` | the default name, how long an empty room stays, how long a room waits for a member the bot couldn't move, the wait between two rooms, and where "your room is ready" notices go |
| `/voicerooms status` | the hubs, the settings and the rooms open now |
| `/voicerooms check` | checks every room against who is in it now (the bot also does this on every start) |

Give the bot **Manage Channels**, **Manage Roles**, **Connect** and **Move Members** in the hubs
and in the categories rooms go in.

## For room owners

| Command | Does |
|---|---|
| `/room rename name` | renames it |
| `/room limit count` | at most this many members (0: no limit). A full room closes like a locked one, and opens again when someone leaves |
| `/room lock` / `/room unlock` | only you, those you invited and the staff can join |
| `/room hide` / `/room show` | only you, those you invited and the staff see it |
| `/room invite member` | lets them see and join it, even locked, hidden or full |
| `/room kick member` | sends them out and keeps them out |
| `/room transfer member` | gives the room to someone in it |
| `/room claim` | takes over the room you're in when its owner has left |
| `/room panel` | the same, as buttons and member pickers |

## Good to know

- **It never deletes a channel it did not make.** It keeps a list of the rooms it made and
  only ever deletes those, once they are empty.
- **Restarts are safe.** Rooms, deletions waiting their grace and settings are kept in storage.
  On every start the bot reads who is in each room again: a room is never deleted with people in
  it, and a room emptied while the bot was away is deleted after its grace.
- **User limits** are kept by the bot: when a room is full it closes to everyone but the owner,
  the members they invited and the staff, and whoever still gets in past the limit is sent off.
  (The bot interface has no voice channel user limit of its own yet.)
- Members whose role is above the bot's can't be moved, kicked out or given a room override by
  it: the host keeps the hierarchy. Their own permissions decide.

## Permissions

| Asks for | Why |
|---|---|
| View Channel | to see the hubs, the rooms and who joins them |
| Send Messages | "your room is ready" in the notice channel, only if you set one |
| Manage Channels | to make, rename and delete the rooms it made |
| Manage Roles | to let owners and invited members in, and keep others out (permission overrides) |
| Connect | a bot can let members join a voice channel only with permissions it holds |
| Move Members | to move a member into their room, and send off whoever the owner kicks |
| `members` | the name of whoever joins a hub, and who is still in each room after a restart |
| `timers` | to delete empty rooms after their grace |
| `storage_bytes` | the hubs, the settings and the rooms it made |
