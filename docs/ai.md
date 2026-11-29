# Setting Muddie up with an AI

Español: [ai.es.md](ai.es.md).

You can ask an AI to set Muddie up for you, in your own words: "read my
life aloud only when it is under 30 %", "make me a profile for Reinos de Leyenda", "give the palette Ctrl+Shift+P",
"make a macro that sends *sur* with keypad 2", "write me a script that
warns me when a tell arrives", "turn the combat sounds down to 40". The AI changes Muddie while it is open, the
way you would yourself, and Muddie checks each change and tells you about it
aloud.

It works with any AI app that can use tools over MCP, the Model Context
Protocol: Claude Desktop, Claude Code, and many others.

## Contents

1. [Switching it on](#switching-it-on)
2. [Telling your AI app about Muddie](#telling-your-ai-app-about-muddie)
3. [What the AI can do](#what-the-ai-can-do)
   - [Plugins of its own](#plugins-of-its-own)
4. [What keeps it safe](#what-keeps-it-safe)
5. [Asking well](#asking-well)

## Switching it on

It is off until you switch it on. In Muddie, open **Settings** (Ctrl+comma,
Cmd+comma on a Mac), go to **AI**, and switch on **Let an AI set up
Muddie**. Switch it off the same way whenever you like. Under it:

- **Only let it look** lets the AI read your settings, rules, scripts and
  plugins, and change nothing.
- **Let it write plugins** lets it make plugins of its own (see
  [Plugins of its own](#plugins-of-its-own)). It is off until you switch it
  on.

Muddie only listens while it is open and the switch is on.

## Telling your AI app about Muddie

Your AI app starts a small helper, `muddie --mcp`, which passes what the AI
asks on to the Muddie you have open. The easiest way to tell it of Muddie
is on that same **AI** page: **Copy the command for Claude Code** copies
the command to paste in a terminal, and **Copy the server for Claude
Desktop and others** what goes in their settings file, both with the path
to this very Muddie.

By hand, add Muddie to the app's MCP servers, with the path to Muddie on
your system:

| System | Path to Muddie |
|---|---|
| Windows | `%LOCALAPPDATA%\Programs\Muddie\muddie.exe` |
| macOS | `/Applications/Muddie.app/Contents/MacOS/muddie` |
| Linux | `~/.local/bin/muddie` |

In **Claude Desktop**, in its settings file (`claude_desktop_config.json`),
on Linux for example:

```json
{
  "mcpServers": {
    "muddie": {
      "command": "/home/you/.local/bin/muddie",
      "args": ["--mcp"]
    }
  }
}
```

In **Claude Code**, in a terminal:

```
claude mcp add muddie -- ~/.local/bin/muddie --mcp
```

Other apps ask for the same two things: the command, the path to Muddie,
and its argument, `--mcp`.

## What the AI can do

There is one way to do each thing, and the tools are named alike: `_list`
to see what there is, `_get` to read one, and `_set` to change or make one.
Rules are taken away with `rule_remove`, and a variable by setting it to
`null`; scripts and profiles are only taken away by you.

| It can | With the tools |
|---|---|
| Read this Muddie's own reference: the scripting API, its types, and how to make a plugin | `reference_get` |
| Read and change the settings: theme, language, speech, sounds… | `settings_get`, `settings_set` |
| See every shortcut and give one other keys | `shortcuts_list`, `shortcut_set` |
| See, change and make profiles: server, port, character, encoding, reconnecting, logs… | `profiles_list`, `profile_get`, `profile_set` |
| See, change, add and take away rules, one at a time: triggers, aliases, macros, timers, gauges | `rules_list`, `rule_get`, `rule_set`, `rule_remove` |
| See, read and write your scripts, and so make modules of your own | `scripts_list`, `script_get`, `script_set` |
| See and change your variables | `variables_list`, `variable_set` |
| See the plugins and switch them on or off | `plugins_list`, `plugin_set` |
| See what a plugin lets you choose, and change it: a mode, the volume of a group of sounds… | `plugin_get`, `plugin_setting_set` |
| See the sounds there are, to play them from scripts | `sounds_list` |
| Try a little Luau, to see what it gives, before writing it into a script | `luau_run` |

Rules, scripts, variables, plugins and sounds are those of the session on
screen, in its profile.

### Plugins of its own

A plugin is a folder of scripts with a `plugin.toml` beside them, which says
what it is called and what it needs (see [Making a plugin](plugins.md)). With
**Let it write plugins** on, the AI writes one with the same `script_set`,
under `plugins/` and the plugin's name:

- `plugins/My plugin/plugin.toml`, what it says of itself;
- `plugins/My plugin/My plugin.luau`, and any other script it runs;
- `plugins/My plugin/lib/name.luau`, its modules;
- `plugins/My plugin/rules.toml`, its rules, if it has any.

Each file is checked as Muddie checks an official plugin's, and the scripts
run again, so a change is tried at once. Then the AI switches it on with
`plugin_set`, as any other. It never writes in the official plugins, nor in
those you installed from git, and one of its own cannot take the name of
one of those. Its plugins are kept in the folder `own-plugins`, beside
Muddie's settings, ready to put in a git repository and share.

## What keeps it safe

- **Off until you switch it on.** And only while Muddie is open.
- **From your computer only.** Muddie listens on this computer alone, and
  only to who has the key it leaves in your configuration folder, which only
  your user can read.
- **Checked as if you did it.** Settings that do not exist, keys a shortcut
  cannot have, rules that cannot be read, and scripts that do not compile are
  refused, with why, and nothing changes.
- **Said aloud.** Each change is told to you, as "An AI changed the rules:
  macro Sur.", and kept among the messages under the bell. All the AI asks,
  done or refused, is written down in `ai.log`, beside Muddie's settings:
  when and which tool, never what it gave. **Open what an AI asked**, on the
  **AI** page, opens it.
- **In the session you mean.** What is of a session is done in the one on
  screen, or in that of the profile the AI names; each answer says whose.
- **Where a profile connects stays yours.** The AI cannot change the server,
  port or encryption of a profile you have, where its password goes.
- **The key is all of it.** Muddie leaves a key in your configuration folder
  for the helper; who has it can do all the AI can. Keep that folder yours.
  **Change the key**, on the **AI** page, leaves out whoever had the old
  one; your AI app needs nothing, as the helper reads it each time.
- **You alone let it in.** The AI cannot switch itself on, nor see your
  passwords, which the system keeps, nor the secrets a plugin asks you for,
  such as a token: it only knows whether you gave one, and cannot change it.
- **Never your secrets in a script.** Muddie tells the AI, as it starts,
  never to write a password, token or key into a script, a rule, a variable
  or a plugin: a plugin that needs one asks you for it in its settings.
- **Scripts stay in your scripts folder,** and Luau the AI runs is closed in,
  as every script is: it cannot reach your files. But it can do what a script
  does: send to the game, change the map, set your variables. Each time, you
  are told.

## Asking well

The AI reads Muddie's own reference, of the very version you have, with
`reference_get`: you need not give it anything. Then:

- Say what you want, not how: "when my life is under 30 %, say it, cutting
  in".
- Ask it to read before it changes: "look at my rules first".
- Ask it to tell you what it changed, and try it in the game.

If something is not as you wanted, ask it to put it back: it can read what
there is and change it again.
