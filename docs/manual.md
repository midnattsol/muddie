# Muddie manual

## Starting

```
muddie                               open the window and ask where to connect
muddie HOST PORT [--tls] [--insecure]   connect straight away
muddie --profile NAME                load a saved profile and connect
```

`--speech` speaks with the system's voice, whatever the settings say,
`--script FILE` runs an extra script (it can be
repeated), and `--insecure` accepts a self-signed TLS certificate.

`--debug` shows on the standard output, as it happens, everything that
happens in the run, one line each: what goes over the protocols, under its
name and way (`GMCP<` for what arrived by GMCP, `GMCP>` for what was sent,
and so `MSDP`, `MSSP`, `MXP` and `TELNET` for the options offered and
answered), the text of the game, what was sent, what the client said, the
scripts' errors and what they note with `log()`, and where the map has the
player. To keep it as well, `muddie --debug | tee muddie.log`. Passwords
are never shown: neither what is typed while the server hides it or right
after it asks for one, nor what the profile logs in with, nor a password
sent by GMCP. What is said on the channels is, so mind whom you give it to.

With a screen reader running, the welcome screen says what to do first:
write an address and press Enter, Tab to the profiles, or make a profile
for a game Muddie knows with **New profile**, in the palette. Once
playing, **F1** says the keys to know.

## The window

At the top, at the left the views of a session, **Game**, **Editor**
(Ctrl+E) and **Layout**, where the panels are arranged; in the middle the field that opens the **palette**; at the right
the **menu** (the three lines): a new session, the settings, the profiles,
the keyboard shortcuts and what Muddie is. At the bottom, the sessions as tabs, what the
one on screen is doing, and the **bell** of the messages the client has given
in it, marked while some are new: all it said can be read there again.
Alt+N opens it with the keyboard on the newest message; the arrows go
through them, and Enter copies one. A plugin offered for the MUD is at its
top, with its Enable button. What
the client says (connected, the map imported, a plugin installed...) is shown
for a few seconds over the bottom right corner, where it moves nothing, and
read aloud; it is never put among the lines of the game, which are the
game's. Over the corner too is what waits for an answer, such as a plugin
offered for the MUD.

A session's tab says its name and, with a dot, how its connection is doing.
A right click on it opens its menu: connect or reconnect, disconnect, edit
its profile (or save it as one, if it has none), and close it.

The palette, **Ctrl+K**, reaches everything: type a few letters of what you
want, such as `timers`, `map`, `theme` or the name of a profile, and press
Enter. It goes to the views and the sections of the editor, opens the
settings at the part wanted, shows and hides panels, connects to
a profile, and runs the commands of the client. Everything the menu does is
in it. It says how many it found; **↑** and **↓** go through them one by
one, round the ends, **Page Up** and **Page Down** a page at a time, and
**Ctrl+Home** and **Ctrl+End** to the first and the last, each said aloud
with where it is; the wheel scrolls it too. Wherever there is more to
scroll to, a faint bar says so.

## Sessions and profiles

Each session has its own connection, scripts and map. The sessions are the
tabs along the bottom of the window, each with a dot that is green while it is
connected. The `+` beside them, or **New session** in the menu, opens another;
sessions in the background keep running and mark their tab when something
arrives.

A new session opens on a welcome screen. Type an address such as
`mud.example.org:4000` or `[2001:db8::1]:4000` and press Enter to connect.
Without a port, Muddie uses 23. **More options** asks for a name, saves
the address as a new profile and opens it for editing.

On the welcome screen, **F6** moves between the address and your saved
profiles. Choose one to play. To duplicate, rename or delete a profile,
right-click it or focus it and press **Shift+F10**.

Open **Profiles** from the menu to edit a profile. Choose it from the list
on the left, where a dot marks each profile in use. In a small window,
choose it from the drop-down at the top. Its page has **Connect**, an
options menu and three tabs.

- **Connection**: the **Server** (host, port, encryption: none, TLS, or TLS
  without verifying the certificate; the encoding; and the **Game
  language**) and the **Login**
  (the character, and its password, kept in the system keyring).
- **Session**: **Auto-reconnect** when the connection drops; **Keep-alive**,
  off or every so often, so that an idle connection is not closed; the
  **Session log**, off, as text or as HTML; and **Download sounds** the MUD
  asks for.
- **Plugins**: those that come with Muddie, the official ones Muddie
  downloads and keeps up to date by itself, and those you download with
  **Install a plugin…** and the address of their git repository, all alike.
  Each has a switch that enables it in that profile; its menu installs it
  again as it comes, and for one from git updates it or removes it from the
  profile; **Update all** updates those from git, and **Check for plugin
  updates** looks for newer official ones. Only install what you trust: a
  plugin can send commands as you.

Changes are saved automatically. If a change requires a new connection,
the profile shows **Changes pending** and **Connect** becomes **Reconnect**.
The status bar continues to show the current server and encryption until
you reconnect. The lock appears once the encrypted connection is established.

Choose **New profile** to fill one in by hand or pick a **Game** from
the templates. Picking a game fills in its address and enables its plugins,
which install what they bring the first time you connect. A profile also
has its own scripts, triggers, map and remembered values, all under
`profiles/<name>/` in the configuration folder (`~/.config/muddie` on Linux,
`%APPDATA%\muddie` on Windows).

Templates come with the official plugins that bring one, as a
`template.toml` in their folder, so a game that has one appears in
**Game** as soon as it is downloaded, with no restart. More are read from
the `templates` folder of the configuration folder, one TOML file each; one
of the same name as one that comes takes its place:

```toml
name = "Some Game"
host = "mud.example.org"
port = 4000
tls = false                       # optional
encoding = "auto"                 # optional
language = "en"                   # optional: the language the game is played in
plugins = ["some-game"]           # optional: the plugins switched on, by id
```

With a character name saved, Muddie answers the first prompt with it. The
password is kept in the system's keyring, never in a file, and is sent when
the server hides typing.

The text encoding is `auto` for nearly every MUD: UTF-8, with Latin-1 for
anything that is not valid UTF-8. Set it only for servers that use something
else, such as `big5` or `koi8-r`.

The **Game language** is the language the MUD is played in, whatever the
language of Muddie's own window: its words for directions are what the map
understands of exits and moves, and what a walk sends. Muddie comes with
English and Spanish; **Automatic** takes the one the game's plugin says, or
the one the MUD says of itself, else English. More are read from the
`languages` folder of the configuration folder, one TOML file each, named
by the language's code (`fr.toml`); one of the code of one that comes takes
its place, and is read again with **Restart scripts**:

```toml
name = "Français"
names = ["French"]                # what else a MUD may call it

[directions]                      # the first word is what a walk sends
n = ["nord", "n"]
ne = ["nord-est", "ne"]
# … e, se, s, sw, w, nw, u, d, in and out
```

## Typing

| Key | What it does |
|---|---|
| Enter | Sends the line. Several commands can be separated by `;`. With **Keep the sent command**, in the settings, the line stays, selected: Enter sends it again, and typing replaces it |
| Up, Down | Earlier and later lines; with something typed, only those starting with it |
| Ctrl+R | Searches the history for what is typed; again goes further back |
| Tab | Completes the word being typed from recent output; with nothing typed, goes to the output as text, and from there back. Shift+Tab goes back through the window: the panels below, the output, the other panels and the bar above; F6 goes to each panel |
| Ctrl+F | Searches the scrollback; Enter goes to the previous match, Shift+Enter to the next |
| F1 | Says the keys to know |
| F6, Shift+F6 | Goes to the output, to each panel and back to the command line, without going through all in them |

Each session keeps its own draft. Editing a line recalled from the history
starts a new draft. At a password prompt, history and completion are off
and you can leave the field with Tab.

With nothing typed, Tab goes to the output as a read-only text, as in
other clients made for screen readers: the newest line is where the
keyboard starts, the screen reader's keys read it by line, word or
character, and Shift with the arrows chooses text to copy with Ctrl+C. It
holds the latest thousand lines, and grows as lines come. Tab, Escape,
Enter or typing goes back to the command line, with what was typed.

Text is chosen in the output by dragging over it, and Ctrl+C copies it; the
keyboard stays in the command line meanwhile, and the output holds still
while text is being chosen. A right click on the output copies what is
chosen, the line under the pointer or all of it, or searches it; the
palette (Ctrl+K) has **Copy all output** too.

While scrolled back, the latest lines stay in view at the bottom. Web
addresses in the output can be clicked, as can links the server marks.

## The palette

What is typed in the command line is for the MUD, all of it. What Muddie
itself does is done from the palette: **Ctrl+K** opens it over the
window, with the game in view behind it. Opened empty, it offers what was
done last and the few things done most; typing finds anything else that
can be done, in the language of the interface, and the places of the map
that have what is typed. Up and Down choose, which is also read aloud with
where it is in the list, and Enter does it; Escape, or a click anywhere
else, closes it. Its foot says these keys.

What needs a word more, as **Mark…**, **Go to…** or **Run Luau…**, asks
for it in the palette's field, which is named, and read aloud, as what it
asks; where there is something to choose from, as places, marks, exits or
plugins, it is offered as you type, and Tab puts the one chosen in the
field. Enter does it; Escape goes back to the search.

What is done answers in the palette, which stays open to read it. A list,
of the rooms found, those near or the areas, is shown under it, to choose
from: Enter on one goes there.

What it does, by group:

- **Session**: connect or reconnect, disconnect, a new session, close it,
  find in the output, copy all of it, log the session, speech, the
  profile and Profiles.
- **Map**: where am I, what is near, exits of this room, explore the map,
  go to…, the way to…, find rooms…, what the map knows of…, I am in…,
  which room am I in (while it is unsure), mark…, note on…, take the note
  off, keep routes off a room or an exit…, forget a mark…, areas,
  show an area…, check the map, rooms the map added, tidy this area,
  remove a room…, import a Mudlet map…, stop going, and undo the map's
  last change.
- **Channels**: each channel read aloud or not.
- **Panels**: each shown or hidden.
- **Scripts**: run Lua…, restart scripts, and each tag on or off for the
  session.
- **Plugins**: each on or off in the profile; check for plugin updates;
  install, update or remove one from git.
- **Settings**, each page; **Help**: the keyboard shortcuts and About.

## The editor: triggers, aliases, macros, timers, gauges, variables and scripts

**Editor**, at the left of the top bar, takes the place of the game
while you work on it; **Game**, Escape or Ctrl+E goes back, and the session
keeps running meanwhile. The sections are on the left, then the list of the
current one and the selected item's details; drag the gap between those two
to trade their widths. Changes are saved by themselves.

**F6** moves between the sections, the list and the details.
**Shift+F6** goes back. In a narrow window the editor scrolls to the
control you reach, keeping the whole column in view when it fits.

A trigger, an alias, a macro and a timer differ in what sets them off; what
they then do is the same choice for all four:

- **Commands**: what to send, one command per line or separated by `;`
  (`;;` is a `;`). They go to the MUD as written, not through aliases.
- **Luau**: a few lines of Luau instead, in an editor that numbers the
  lines, colours the code and marks the line of a mistake with what is wrong.

The editor fits what it holds, from three lines for commands and eight for
Luau up to twenty, and scrolls past that. The grip under it makes it taller
or shorter, by dragging it or with the arrow keys, and a double click or
Home fits it to its contents again; the height chosen is kept for every
editor of the same kind. The button at the right of **Do** opens the editor
over the whole window, and Escape closes it.

Each kind, and what else there is:

- A **trigger** goes off when a line of output matches. Besides its action
  it can say something, play a sound, colour the matched text or hide the
  line, or show it in a panel. `%1`, `%2`… in its commands are the groups of
  its pattern; a script has them in `m`.
- An **alias** goes off when you type a command; `%1` is the rest of what
  was typed.
- A **macro** goes off when a key is pressed. Press **Record a key** and then
  the key: function keys, combinations with Ctrl or Alt, and the keys of the
  numeric keypad can be used. The keypad's digits are one key with Num Lock
  on and another with it off, so it can walk with Num Lock off and type
  numbers with it on; record the key in the state you will use it in. The
  key recorded is said, and so is what else has it: one of Muddie's
  shortcuts, which the macro goes before, or another macro.
- A **timer** goes off after a while: every so many seconds, or once.
- **Scripts** are Luau code that is always loaded, for what no rule can do:
  building the map, acting on what the MUD reports. They are the profile's
  `.luau` files. The `+` offers examples to start from: a map the MUD draws
  itself, a map it sends whole, a map read from the room descriptions, and
  words to complete given by the MUD. A script is saved, and run, a
  moment after you stop typing; the triangle does it at once, and under its
  name it says when it ran, or what kept it from running. Only that script
  is run again: the others, and the rules, go on with all they keep, and
  saving a rule does not run the scripts again either. The switch beside it
  says whether a script is run by itself when a session starts; switched
  off it is kept, and can still be run by hand with the triangle.

**Folders** keep each section in order: triggers, aliases, macros, timers, gauges
and scripts. Make one with the folder button beside **+**; it is named as it
is made, and named again from its menu (a right click), with a double click
or with **F2**. A click on a folder chooses it, and its details show what it
holds, its switch, and buttons to add a rule or a folder in it, to rename it
and to delete it; a click on its arrow opens or closes it. The button beside the
folder button closes every folder, or opens them all when all are closed. Folders are closed at first,
but for those the one chosen is in; those opened stay open, for each
profile, from one session to the next, and a search or a tag shows all it
finds in them.
Drag a rule onto a folder to put it there, or between two rules to put it in
their place; a folder is dragged into another the same way, or onto the top
or bottom edge of one to go beside it. While what is dragged is in a folder,
the toolbar becomes a strip to let it go on, to take it out of every folder.
What it would do is written by the pointer; the list scrolls at its edges, a
closed folder held over opens, and letting go out of the list, or Escape,
gives the drag up. **Alt+↑** and **Alt+↓** move the one chosen, a rule or a
folder, among those beside it, and **Alt+←** out of the folder it is in; a
folder's menu and its details move it into another. Its details have the folder too, to
choose. Deleting a folder leaves what it held in the folder it was in. A
folder of scripts is a folder on the disk, in the profile's `scripts`. Each
folder has a switch: switched off, nothing in it runs, however deep.

**Restart scripts**, under the sections, runs every script and rule again as
when a session starts, keeping the variables; under it, when that was done
and how many failed, and the scripts that failed are marked in the list.
**Restart scripts**, in the palette, does the same.

The list is a tree, and answers the keys a tree does while it has the
keyboard (Tab stops on it once, at the one chosen) or nothing has:
**↑** and **↓** go to the line above or below, folders included, **Home**
and **End** to the first and the last, **←** closes a folder or goes to the
folder around, **→** opens a folder or goes into it, **Enter** opens or
closes it, **F2** renames what is chosen, and **Del** deletes it, a folder
too.

Every change to the rules can be undone with **Ctrl+Z** and redone with
**Ctrl+Y** or **Ctrl+Shift+Z**, in a field too, where what is typed without
stopping is one step; what is undone is chosen and said. A script or a
variable deleted is had back from the bar that says it was deleted. The
palette has **Undo** and **Redo** while the editor is open. Escape leaves a field being typed in
before it leaves the editor. Several things are chosen as in a file manager: **Ctrl+click** adds one or
takes it away, **Shift+click** chooses all from the one chosen before,
**Ctrl+A** all that is shown, **Shift+↑** and **Shift+↓** one more, and
**Escape** leaves one. With several chosen, the details show what they have
in common, and what is changed there is changed in all of them: their
switch, their folder, their tags; deleting them deletes them all, to be had
back at once with **Undo**. Dragged, they go together. A right click on a
row offers the same: switch, move to a folder, rename, delete. Its menu acts
on the row it is opened on, ringed while it is open, or on all that is
chosen if the row is among them, and leaves what is chosen, and its details,
as they were. Menus open as the right button is pressed, and Escape closes
an open menu alone.

**Tags** switch together what belongs together whatever its kind and its
folder: a trigger, two aliases and a macro tagged *combat* go off together
when *combat* is switched off. Give tags in the details of each thing, by
typing them or choosing among those there are. The tags are listed under the
sections, each with its switch and how many carry it; choosing one narrows
the lists to what carries it.

Something runs while it, every folder it is in and every tag it carries are
switched on; its details say which of them keeps it from running, if one
does. The switches in the editor are what is saved, and how a session
starts. In the palette, **Tag** and its name switch a tag for the session in
course, as a script does with `tags.disable(name)`, and a script switches
any folder or rule by its place, as `triggers.disable("Combat")`; what is
saved does not change. The same key can be bound by several macros, so that
it does one thing while one is on and another while another is: the first
that is on is the one that runs.

**Variables** are values with a name that are kept: who you are hunting, how
many you have killed. They are listed and changed in the editor, each with
its type, by the name a script knows it by: `string`, `number`, `boolean`,
`array` or `table`. Each type is edited as what it is: a switch for a
boolean, a row per item of an array, a key and a value per field of a table.
In the commands of a rule or a macro, `$name` is replaced by the value, and
`$name.key` or `$name.1` by what is inside a table or an array; a script
reads and changes it as `vars.name`. They belong to the session: with a saved
profile they are kept with it, and without one they last until the session is
closed, going into the profile if it is then saved.

A mistake in one rule or script is reported with its name and does not stop
the others. Triggers and aliases have a box to try them out: paste a line
from the MUD, or type a command, and it says whether it matches and what it
would do.

They are saved in the profile's `rules.toml`. For anything more, start with
[your first scripts](first-scripts.md), then the [reference](scripting.md), and to make a plugin for a MUD,
[plugins](plugins.md).

## Panels

Around the output there can be panels: the map, the gauges, and panels of
text. A profile starts with the map at the right and the gauges below; the
MUD's channels get a panel of their own, **Channels**, under the map, when
the first of them comes. A panel is called what it was named, whatever the
language of the interface: the usual ones are in English.

Every panel has a header: six dots to drag it by, its name (or the names of
the panels that share its place, as tabs), the tools of its kind, and its
menu (the three dots). They are arranged on the game by dragging, or in
**Layout**, beside **Game** and **Editor** in the top bar.

**Layout** lists the panels by the side they are on, with **+** to add one,
and shows a picture of the window with the one chosen marked; clicking a
panel in the picture chooses it too. For the one chosen: its name, whether
it is shown, its side, its place there, the width or height of its side,
the panel it shares a place with as a tab, what goes with its kind, and
removing it. **Arrangements** puts every panel at once as **Classic** (the
map and the panels of text at the right, the gauges below), **Wide screen**
(the map at the left) or **The game alone** (all hidden, kept to show
again). With the keyboard, the arrows go through the panels, and Alt with
Up or Down moves the one chosen on its side, Alt with Left or Right to
another side, saying where it is now. Escape goes back to the game.

- **Drag** a panel by its dots to another side of the window, or to another
  panel: on its upper or lower half (left or right, above and below the
  output) to go before or after it, on its middle to share its place as a
  tab. Drag the edge between two panels, or between a panel and the output,
  to size them; the keyboard reaches the edge too, with its arrows, unless
  a screen reader is running, where it would be one more stop: panels are
  sized in Layout then. With the keyboard, **F6** goes from the name of one
  panel to the next, and Tab from there into it, its menu button first.
- Its **menu** has **Rename…**, **Move in Layout…**, where the keyboard
  moves it, what goes with its kind (the channels for one of text, and
  whether what is put in it is read aloud; editing the gauges; for the map, its appearance, showing every area or another, undoing
  the last room it added, and under the name of each plugin what it offers
  to do with the map), hiding it and removing it. **Rename…**, or a double
  click on the name, turns
  the name in the header into a field: Enter keeps what is written, Escape
  the name it had.
- **A whole side** can be collapsed, with all its panels, from the arrow
  to the edge in the header of its first panel. It leaves a thin strip
  with the arrow that expands the side as it was, where the other one
  was, and the names of its panels: any of them expands it too, with
  that panel on show. A panel shown or added on a collapsed side
  expands it too; **Ctrl+M** shows or hides the map alone.
- **Side panels at full height**, in **Layout**, decides who gets the
  corners: with it, the panels beside the output reach the top and the
  bottom of the window.
- Panels are **added** from **Layout**: of text, the map, or
  gauges. There is one map; of the others, as many as wanted. The palette
  lists them all too, each to show or hide.
- A tab that gets something while another is on show is marked.

The layout is kept with the profile.

What a panel of text shows comes from elsewhere. A trigger can show the lines
it matches in a panel, and hide them from the output so that they are only
there: that is how tells, or combat, get a panel of their own. A script can
write to one with `panels.add(name, text)`, or put a whole text in it with
`panels.set(name, text)`. A panel can also be told to show the MUD's channels,
from its menu.

The **gauges** are made and changed in the editor, under **Gauges**; the
menu of a panel of gauges, and the palette, lead there. A gauge made there
can also be pressed where it is shown, to change it over the game in the
same details, with the way to the editor. Each gauge says which panel it is shown in, so that yours can be below
and an enemy's beside the map, and they are shown in the order of the
editor's list: drag one there, or press Alt+Up or Alt+Down, to move it. A gauge
follows something the MUD reports, or a variable, and is one of these kinds:

- **Bar** and **Cells**: how full something is, of its maximum.
- **Number**: a number as it is, such as gold or level.
- **Light**: on or off, for what is so or is not: hidden, poisoned.
- **Text**: what the MUD says, as words: a stance, a target.
- **Effects**: what the character is in, each as a label in its colour, only
  while it lasts: poisoned, blessed, in combat. It follows a list, or a table
  by name; each one a name, or a table of `name`, `about` and `colour`. As
  many as fit in the panel are shown, and the rest under one more, **+3**,
  that lists them; what each is shows on hovering it, and is read after
  its name.
  Read all together, with Alt+0, effects are read by their names alone.

**Read aloud** says how its changes are read: as usual for its kind, never,
after what is being read, cutting in on it, or cutting in only under the
lowest of its colour steps. They are not while the game is not read
aloud, unless they are told to be.

Say where the value is, and the maximum for those that have one: a GMCP
package and the fields inside it (`Char.Vitals.health.current`), the name
of a MSDP variable, or a variable of the editor's (`hp`, or `bag.gold` for a
field inside one), which a trigger or a script sets: for MUDs that only say
it in their text. **Incoming data** and **Variables**, in the editor, show
what there is. Choose its colour, and for
those with a maximum the colours it takes as it gets low: yellow under 60 %,
red under 30 %, as many steps (`steps` in a `rules.toml`) as wanted, kept in order. A light can have a
colour for when it is off as well, to say which of two things is so: red for
poisoned, green for not. Tab reaches each group of colours once. Use the
arrows to choose a colour, or Home and End for the first and last.
Alt+0 reads the gauges aloud.
With a screen reader, the panels of gauges are drawn and are not there for
it: neither told, nor come to with F6 or Tab. What they show is read with
Alt+0, said as it changes, and given to scripts.

A gauge is said as it is seen to change: falling under one of its steps,
as it turns colour, and once under one, each tenth more it falls; a step
it wavers about is said once, until it has risen clear of it. A light,
words or effects are said when what they say changes. Reached with Tab, a
gauge made in the editor says what it is, and pressing it opens it.

### Plugins

Muddie itself knows the ways of no MUD in particular: those are plugins, in
each profile's **Plugins** tab in the Profiles window, switched on and off
per profile, whether they come with Muddie, are official or were downloaded
from git. A plugin is scripts, and a `rules.toml` with the gauges it brings,
if any. One from git is the repository it was downloaded from, kept in the
`plugins` folder; an official one is downloaded by Muddie as a small zip from
a release of the Muddie plugins on GitHub, and kept in the `official-plugins`
folder of the configuration folder. Both are installed in a profile as the
others are; if a plugin from git has the id of an official one, the one from
git is used. What a plugin installs goes in a folder of its name, among the
scripts and among the gauges: switched off, the plugin switches those folders
off, and what you switched off in them stays so when it is on again.

**Official plugins** are looked for each time Muddie starts, unless **Update
plugins automatically** is off in the Updates settings, and on demand with
**Check for plugin updates**, in the palette and in the profile's plugins,
which says how it went. Nothing is touched unless what arrives is whole and
right: offline, an error, a damaged zip or a plugin that does not read leave
what is on disk as it is. A zip with anything unsafe in it, such as a path
that leaves its folder, a link or an oversized file, is refused whole; what
this Muddie does not know in it is left out. A
plugin may ask for a version of Muddie, with `muddie = "0.4.0"` in its
`plugin.toml`; if this Muddie is older, the copy on disk is kept and Muddie
says so once.

A profile that is not connected takes a new version at once, as it does when
opened, keeping what you changed in its scripts beside them as
`.before-update`. A connected one is never changed in the middle of a game:
it takes it the next time the profile is opened. If a plugin for the MUD
arrives while you are connected, it is offered as any other. The first time
you connect, if nothing was ever downloaded and the download is on its way,
Muddie says **Downloading plugins…** and waits up to five seconds before
connecting either way; disconnecting meanwhile cancels connecting.

Included in Muddie is one plugin, and the official ones, such as the one for
Reinos de Leyenda, are downloaded.

- **Standard GMCP and MSDP** makes something of what many MUDs send the same
  way: `Char.Vitals` and the MSDP vitals as gauges, which are in the editor
  to change like your own, `Room.Info` and MSDP `ROOM` as the map,
  `Comm.Channel.Text` as channels. It is on in a new profile; switched off,
  the client makes nothing of them by itself, and scripts still get them.
- **Reinos de Leyenda**, official, gives that MUD its gauges, in two panels: **Puntos**,
  life, energy, and faith for a character who has it, and **Efectos**, the
  states the character is in, the worst first, each with what it is. It shows
  its channels, each in
  its tab, and gives it its map: the one the MUD publishes, taken when the
  session has none. After that the map only changes when you ask: when the
  MUD publishes a newer one, a notice says so on connecting, and
  **Sync with the official map**, in the map's menu and the palette,
  brings it, keeping what you set on the map. It follows you on it by each
  move, checked by the room the game writes, so that lag does not lose it,
  and walks in Spanish. The published map names some rooms with something
  said in them as they were mapped, with their names cut short, or with
  nothing, and the MUD renames rooms, opens exits and builds rooms of its
  own: **Keep the map up to date as you go**, a switch in the map's menu
  and the palette, on unless switched off and remembered in the profile,
  has the map learn as you go (see "The map", below); what it learnt stays
  when the map is brought up to date. What it shows is in English or
  Spanish, as the interface is. It
  is off until asked for. On connecting to that MUD it is offered in a
  notice over the bottom right corner: **Enable** switches it on there and then, and **Not now**
  puts the offer away for that profile. The MUD sends nothing over GMCP until
  you type `consentir gmcp on` in the game; if nothing has come a minute and
  a half after entering the game, the plugin says so.

Switching one does not run your scripts again. One made of scripts, as
Reinos de Leyenda, is installed in the profile the first time it is
switched on, in sight in the editor: its scripts in a folder of **Scripts**
named after it, its gauges among those of **Gauges**, in the panels they
name: one of that name, the panel of gauges the profile came with if
nothing is shown in it, or a new one. They are the
profile's to change, as any of yours; switching the plugin off switches
them off. When a new version of it comes, with Muddie or downloaded, it is
brought up to date by itself as the profile is opened: what it installed
before and no longer has goes, and what you added stays; a script of it you
changed is kept beside it, in a file ending in `.before-update`. **Install again**, in its menu, puts back what it
installed as it comes at any time. Connecting to a MUD that has a plugin
switches it on first, unless it was switched off in the profile.
In a session without a profile there is nowhere to install it: it runs as
it comes, for that session, and is gone when the session ends.

### Channels

What is said on the channels of a MUD (chat, guild, tells...) goes to the
panel of channels, **Channels**, made under the map when the first of them
comes. It has a tab for each
channel, and one for all of them together; a tab turns yellow, with a dot,
when something is said on it that you have not looked at. Any text panel can
be one of channels: **Show the MUD's channels here**, in its menu.

A MUD that sends its channels the usual way over GMCP (`Comm.Channel.Text`)
fills them by itself. For one that does it its own way, a script says which
channel a line is of with `channels.say(name, text)`; for one that only sends
text, a trigger can.

A script can also say which panel a channel goes to, by the panel's name:
`channels.say(name, text, {panel = "Talk"})`. A panel of that name that you made
yourself is used as it is, wherever you put it; if there is none, one is
made. So the public channels can be in one panel and whispers in another,
each with its own tabs. The panels go by their names: one renamed is another
panel to the script.

## Incoming data: what the MUD sends

**Incoming data**, the last section of the editor (Ctrl+D goes straight to
it), shows what the MUD sends besides text, with GMCP or MSDP, as it comes: each
package or variable with its values one by one, the message as it came, and
those before it. It is where to look before making a gauge or writing a
script. **Copy the path** takes what leads to a value, such as
`Char.Vitals.health.current`, and **Make a gauge** makes one that follows a
number, with the maximum that goes with it if there is one beside it.

At the top are the **protocols**: lit, those in use; dim, those the MUD
offered and Muddie does not use; fainter, those it did not offer. A MUD that
offers neither GMCP nor MSDP sends only text, and what is said on its
channels comes as lines of the game, for triggers to pick out. Besides GMCP
and MSDP, what comes by MSSP, the tags of MXP, the sounds of MSP and what
comes with an option Muddie does not know are listed too; choosing a protocol
lists what came by it alone.

Nothing is kept while the view is closed, so that it costs nothing: the list
starts when it is opened. **Record in the background** goes on
keeping it, to see what comes on connecting, and **Clear** empties the list.

## The map

The map draws itself as you walk, on servers that report rooms through GMCP
or MSDP, and is saved per profile. Scripts can map other servers, or take
the map a MUD publishes made with Mudlet, as the plugin of Reinos de Leyenda
does; **Import a Mudlet map…**, in the palette, takes one from a file of your own.

On servers that do not say which room you are in, only its name and exits,
the map works it out from those and the exit you took. Where several rooms
are alike, as in a desert, it says it is not sure and follows each it could
be until a move tells them apart; **Which room am I in**, in the palette, lists them, to say which.

Each room is drawn in its colour: a map imported from Mudlet keeps the colours
of its rooms, which in most MUDs follow the land (sand, forest, rock), and
scripts can colour rooms too. The room you are in glows and is ringed; while
the map is unsure, each room you may be in is ringed. During a walk, the way
still to go is drawn over the map, and the room it ends in is ringed. A line
joins rooms that lead to each other; one with an arrow at its end goes one
way only, a dashed one is an exit off the compass (`enter portal`), and a
short stub leads to a room not drawn. Inside a room, a triangle up or down
marks a way up or down, and a dot an exit off the compass. A room kept off
routes is struck through in red, and an exit kept off routes is red. Zoomed in far enough,
each room's name is written under it. When you move, the view glides to
the new room. Where the area has rooms on more than one level, the levels
are over the map's top right corner, one above another: ▲ goes up, ▼ down.
**Show an area…**, in the map's menu or the palette, looks at another area
without going there, if the map has more than one.
**Tidy this area** draws it again from scratch, from where you are, each room
the way its exits say, on its own level. It is done only if that draws it
better: if more exits would point the wrong way, or more rooms would lie on
another, the area is left as it is and the map says why, so a map drawn by
hand is never made worse.
A map imported from Mudlet before this version of Muddie read its colours is
taken again the next time the plugin asks for it.

Everything the map shows can be said: what the palette does with the map
tells where you are, what is around, where each exit leads and the way to
anywhere, and goes there. Typed in the palette, the name of a place lists
the places of the map that have it, under **Places**, each once with where
it is and how many moves away, the nearest first, the rooms marked with
**Mark…** and the rooms whose note has it: Enter goes there, and Shift with Enter says the way
without going. Going somewhere says how far, and the regions the way goes
through; nothing of what the game says on the way is left unread. Escape in
the empty command line stops the walk.

Where a room is, its region, is its area; a plugin can teach how its MUD
names rooms instead, as the one of Reinos de Leyenda does: there the region
is what a name begins with, as Anduar in "Anduar: Plaza Mayor".

| Action | What it does |
|---|---|
| Click a room | Chooses it: ringed, and told under the map: its name, number, how many moves away and which way, and its exits. A click on nothing chooses none |
| Alt+E (Ctrl+E on a Mac), or **Explore the map** | Explores the map with the keys, from where you are, without moving: the map takes the keyboard and says so |
| Arrows, the digits as on a keypad, Page Up and Down | Move the room chosen along its exits, from yours if none is; the view follows it |
| The keypad | By where its keys are, Num Lock on or off: the digits are the compass, minus and plus up and down, slash and star in and out, 5 says the room again, Enter goes there |
| Home | Back to your room |
| Backspace | Back to the room chosen before, and the one before it, to where you began |
| Space | Says the room chosen again |
| Ctrl+I (Cmd+I on a Mac, as the rest with Ctrl here) | Says all the map knows of it |
| Ctrl+L | Says what is near, up to ten moves around it, as **What is near** lists it: rooms with a mark or a note and the way into each other region first, then the other places, the nearest first |
| Ctrl+F | Searches the map: type, Enter says how many were found and the first; the arrows go through them; Enter again goes to the one said, on the map. Escape goes back to the map |
| Ctrl+B, Ctrl+N | Marks the room chosen, or writes a note on it (an empty one takes it off) |
| F1 | Says all these keys |
| Enter, Shift+Enter | Go to the room chosen; say the way there without going |
| Shift+F10, or the menu key | The room's menu, as a right click: all that is done with it, and each of its exits, in, out and those of a name of their own too, to follow |
| Escape, or typing | Back to the command line, with what was typed; while walking, Escape stops first |
| Double-click a room | Goes there, one move at a time, waiting for each to succeed |
| Right-click a room | Go here, the way there, what the map knows of it, I am here, which tells the map where you are, Mark…, Note…, keep routes off, Appearance…, each exit to follow, Tidy this area, Show all areas |
| Drag | Moves the view; the wheel zooms |
| Shift+drag a room | Moves it to another cell |
| ▲ and ▼, over the map's top right corner | Look at the level above or below, said; **Back to my position**, at the top left, returns |
| The buttons beside the map's title | Where am I, Tidy this area, stop going; the dots hold the rest: Show all areas, Show an area…, Map appearance…, undoing the map's last change, and hiding or removing the panel |

Exploring, each room is said short, as one who does not see it wants it:
its name, and its region on coming to another; how many moves away and
which way; its exits, in the MUD's words, in the order of the compass;
and only when so, that it has no way straight back, its doors, open, shut
or locked, exits kept off routes or not explored, that it is kept off
routes, its marks and its note. Reached with Tab, the map starts
exploring as Alt+E does; while the map is not sure where you are, it says
so, and from which of the rooms alike it starts. **Show an area…** says
the area's rooms and levels, and explores it from its room nearest you.
Hidden, or left for the editor, the map is explored no more, and says so. Its number is not
said, but it is under the map. While exploring, the keys are the map's:
nothing bound to the keypad, F1 or the map's Ctrl keys is sent to the MUD,
and a key whose macro sends only a direction moves on the map that way, so
the keys that walk in the game walk on the map too. Nothing is
sent until you press Enter on a room or go back to the command line. Which way a place lies is said in the palette and by **What the map knows of…**
too, when it is in your area and level.

A room kept off routes is never walked through, only into, and an exit
kept off routes is never used. Both are kept when the server reports the room again.

**Map appearance…**, in the map's menu, chooses the colour and shape (square,
circle, diamond or hexagon) rooms are drawn in, and **Appearance…**, in
a room's menu, its own colour and shape and a character or two written in it, for the room
or for every room called as it is. A room takes the map's colour and
shape unless it has its own: one set for it, or, for its colour, one the
map imported brought. What you choose is kept with the map: when the server
reports the room, and when the map is taken again.
Maps imported from Mudlet bring their rooms' colours and symbols, and their
doors, drawn as a small square on the exit: hollow while open, filled
while shut, red while locked.

For a MUD that does not say which room you are in, a plugin can have the
map learn as you go from the room the game shows, never on one sighting
alone, nor from a room it does not know for certain you were in. A room
is known by where it is as much as by its name: when the exit you took
leads to a room with just the exits the game shows, and no room next to
where you were has the name shown with them, the map follows you there
though it names it otherwise, as maps imported from elsewhere name some
rooms with what was said in them as they were mapped, cut short, or not
at all, and MUDs rename rooms. What it learns:

- **Rooms it has not.** Gone to by the compass from a room it knew you
  were in, where it has no exit or one leading to no room, a room the game
  shows with a name and exits that are all directions is added, but only
  after looking for it among the rooms it has: that way from where you
  were, with that name and those exits, it links to it rather than have
  it twice. A room added is drawn with a dashed border, and said to be
  added; its exits are said not explored until you take them, and the way
  back is not assumed until you walk it. **Rooms the map added**, in the palette, lists them.
- **Names.** Once your next move is to a room as the map has it, by its
  name and with every exit it has among those shown, the rooms you went
  through between are given the names the game showed.
- **Exits it lacks.** Coming from a room it knew you were in to one by
  its own name that shows more exits than it has, it adds them, leading
  to rooms not explored until you take them.
- **Exits that lead elsewhere.** When an exit took you to a room beside
  the one the map has it lead to, and your next move bears that out, the
  exit leads there from then on.
- **Exits never shown** are not taken away, as a door shut or an exit
  hidden is not shown either: **Check the map** lists those the game has not
  shown the last three times you came, for you to look at.

A notice says what it learnt a moment after, with whatever else it learnt
meanwhile, and **Undo the map's last change** undoes it, the last first. When the map is
imported again, what it learnt stays; a room it added that the map imported has
by then, reached from a room by the same exit and with the same name and
exits, becomes that room, with your notes and names.

Maps made by hand gather rooms left over: a copy of a room, in its very
place and of its name, that no other room leads to, made when a room was
made again instead of fixed. Muddie keeps them but leaves them aside: they
are not drawn, nor found, nor taken for where you are. **What the map knows of…** with the
room's number says so, and which room it copies; should a way to one be
made, it is one of the rest again. Of several rooms drawn in one place, a
double click walks to one there is a way to.

## Speech

Muddie reads each new line aloud, the same way on every system. In the
settings, **Speak with** chooses what reads it:

- **The screen reader** (the default): the one you use, Orca, NVDA, JAWS or
  VoiceOver, with its own voice and settings, and on your braille display
  too. While no screen reader runs, nothing is said, so a sighted player
  hears nothing they did not ask for. Open or close one while Muddie runs and
  it says which it speaks with now.
- **The system's voice**: speaks whether or not a screen reader runs, at the
  speed and in the language set below it.
- **Nothing**.

**Read the game aloud** in the palette stops reading the game in that
session, and brings it back, with the system's voice if there is no screen
reader: what Muddie says of itself, the review keys and the map are still
said. What is said on the MUD's channels is read too, after the channel's
name, and what a trigger puts in a panel of text, after the panel's name;
what was just read as a line is not read again so. **Read the channels** in
the settings turns the channels off, and **Read aloud**, in the menu of a
channel's tab or of a panel of text, that one alone. **Read the prompt**
off leaves the prompt unread after each command, and **Do not read it
aloud**, in a trigger, any line it matches: both are shown and read back
with the review keys. **Interrupt with new lines** has new lines cut short
what is being said, for games where what came before is soon old: a room
that comes in many lines at once is read whole. Only the session on screen
is read; others are read again when they are shown.

| Key | What it does |
|---|---|
| Ctrl | Silences speech, of every session |
| Alt+Up, Alt+Down | Reads the previous and next line of output |
| Alt+Home, Alt+End | Reads the first and last line |
| Alt+1 ... Alt+9 | Reads the most recent lines |
| Alt+Shift with the same keys | The same for a panel of text: the channels' at first |
| Alt+Shift+Left, Alt+Shift+Right | Chooses the panel of text Alt+Shift reads |
| Alt+C | Copies the line read last |
| Alt+O | Does what the link of the line read last does |
| Alt+0 | Reads the gauges |
| Alt+N | Opens the messages |
| Alt+M | Says where you are by the map, and how far a walk has left |
| Alt+E | Explores the map with the keys, from where you are, without moving |
| Left, Right, Home, End | In a row of tabs, shows the one beside, the first or the last: Tab reaches only the one shown |

On a Mac, Option types characters (@ on a Spanish keyboard is Option+2),
so the shortcuts held with Alt and a letter or a figure are held with Ctrl
there (Ctrl+1 … Ctrl+9, Ctrl+0, Ctrl+M), those held with Alt and an arrow
with Option, Reconnect is Cmd+R, and those written here with Ctrl, Cmd. The
window of keyboard shortcuts shows them as they are on each system. If
Ctrl+1 … Ctrl+9 switch desktops on a Mac (Mission Control's shortcuts,
off unless turned on in the system's Keyboard settings), turn those off to
read the latest lines.

Everything can be done from the keyboard. Tab goes through the window as
it is read, top to bottom; Shift+F10 or the menu key opens what a right
click opens; the arrows move an edge between panels once Tab is on it, and
the new size is said; and opening a dialog with the keyboard puts it on
its first control. In an editor of code Tab inserts a tab; Escape and then
Tab move on to the next control.

The review keys cut short what is being said, so moving through the lines
is quick, and say "First line" or "Last line" at either end. Tab, completing
a word, says the word, and Ctrl+R the command it found. Sending a command silences what was still queued. For the system's
voice, set the language (`es`, `en`...) to that of the MUD, so its text is
read with the right voice.

## Sound

Scripts and triggers can play sound files. A MUD can ask for sounds and music
too, in three ways that go the same: the MUD Sound Protocol (`!!SOUND`,
`!!MUSIC`), the `sound` and `music` tags of MXP, and GMCP's `Client.Media`.
Sounds are looked for by name in the profile's `sounds` folder and then in
`sounds` in the configuration folder; one of a kind (`T=combat`) may be in the
folder of that kind, and a name with `*` or `?` in it is any of the files it
stands for.

A sound you do not have is fetched from where the MUD says it is on the web,
kept in the cache folder (`~/.cache/muddie/media`) and played; next time it is
already there. Only sound files are fetched, only over HTTP or HTTPS, and none
larger than 25 MB. Fetching reaches a server the MUD names, as a web page
does; **Download sounds**, in the profile's **Session**, switches it off,
and then only the sounds you have are played.

A sound with more priority stops those with less, and is not played over one
with more. There is one music at a time, which goes on if it is asked for
again. A sound can be played several times or until stopped, and stopped by
name, kind, tag or key. Starting part way in, ending early, and coming up or
dying away are done on every system. The MUD's sounds are a group of their
own, `"mud"`, which a script can make louder or quieter.

## What a MUD can do: the protocols

Muddie agrees with a MUD on what both can do when it connects; **Incoming data** shows
what was agreed. Nothing here needs setting up.

- **GMCP**, **MSDP**, **MSSP**: data beside the text, which gauges, the map
  and scripts use. With MSDP, the MUD is asked which variables it has and then
  for all of them.
- **MXP**: text the MUD marks up. Links to click: one that sends a command,
  one that puts it in the command line to be finished, one to the web, and
  one that offers several commands, of which a click sends the first and the
  other button shows them all; pointing at a link says what it is for. Bold,
  italics, colours, rules and paragraphs. The tags and names a MUD defines
  for itself. Values it names, which scripts hear as the `"mxp"` event with
  `{name, value}`; gauges that follow them, shown with the others; frames,
  which are text panels by their name, and text sent to them; sounds; and the
  name and password of the profile when the MUD asks for them. A picture is
  shown as its name, which opens it. Where a MUD asks to go on at another
  address, that is said and left to you.
- **CHARSET**: the encoding of the text, agreed with the MUD and then used to
  read it. The one set in the profile is asked for if there is one.
- **MCCP** compresses what is sent each way; **NAWS** tells the MUD how much
  text fits, and again when that changes; **MTTS** and **MNES** tell it what
  the client is: its name, version, colours, and whether a screen reader is
  in use.

## Settings

**Settings**, in the menu (Ctrl+,), are one window with a tab for each of
its pages; each profile's are in the Profiles window. A row says what it
is at the left, with what it does under it when that needs saying, and has
its control at the right.

- **General**: the language and the interface scale.
- **Appearance**: the theme (Dark, Graphite, Mocha, Dusk, Tokyo Night, Nord,
  Light, High contrast), and for the text of the MUD its colours, its font
  (MesloLGS NF unless another is chosen: JetBrains Mono, which also comes
  with the program, or any monospaced font installed), its size and its line
  spacing, with a sample.
- **Text**: the scrollback, timestamps, and whether a sent command stays in
  the command line.
- **Speech**: what reads aloud, whether new lines interrupt, whether the
  channels are read, and the speed and language of the system's voice.
- **Keys**: every key Muddie uses for itself, the same for every profile,
  grouped by where it works: everywhere, reading, the command line,
  exploring the map, the editor and Layout. Press a shortcut's keys and then
  the new ones: they are said, or why they cannot be (they type, or Muddie
  uses them already there); Escape keeps those it had. Its menu (Shift+F10)
  adds more keys, leaves it without keys, or gives it its own back with
  **Reset**. Keys of the numeric keypad can be chosen too, and on the map
  any key. Tab, Escape, Shift+F10 and copying stay as they are. A macro on
  any keys goes before them, and so do the keys a script chooses with
  `shortcuts` (see [scripting](scripting.md#change-muddies-own-keys-shortcuts)),
  which the row says.
- **AI**: whether an AI may set Muddie up, only look, or write plugins of
  its own; the command that tells Claude Code of this Muddie, and what
  Claude Desktop and other applications take, each to copy; what an AI
  asked, to open; and a new key, which leaves out whoever had the old one
  (see [Setting Muddie up with an AI](ai.md)).
- **Updates**: whether Muddie looks for a newer version each time it
  starts, and whether the official plugins are brought up to date; which
  Muddie this is, and **Look for a new version now**, which says what it
  found. A newer one is offered, never put in place without asking, and
  only for a Muddie installed from a release.

A session without a profile connects, keeps its connection and logs as a new
profile would; the plugins that come with Muddie run in it as they come,
for that session, with nothing installed. Muddie's settings are saved in `settings.toml`, each profile
in its `profile.toml`.

## Languages

The interface follows the language of the system; **Settings** can fix it.
English and Spanish come with the program. Translations are gettext
catalogues: to add a language, copy `po/muddie.pot` from the sources to
`<language code>.po` (`fr.po`, `pt_BR.po`), translate it with any gettext
editor such as Poedit, and put it in the `locale` folder of the configuration
(`~/.config/muddie/locale`). It then appears among the languages. A file there
also replaces a built-in translation of the same code. `muddie --check fr.po`
says what is wrong with one before you use it: a missing language name, or a
translation whose `{0}` and the like are not those of the English.
