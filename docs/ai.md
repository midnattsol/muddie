# Setting Muddie up with an AI

Español: [ai.es.md](ai.es.md).

You can ask an AI to set Muddie up for you, in your own words: "read my
life aloud only when it is under 30 %", "give the palette Ctrl+Shift+P",
"make a macro that sends *sur* with keypad 2", "write me a script that
warns me when a tell arrives". The AI changes Muddie while it is open, the
way you would yourself, and Muddie checks each change and tells you about it
aloud.

It works with any AI app that can use tools over MCP, the Model Context
Protocol: Claude Desktop, Claude Code, and many others.

## Contents

1. [Switching it on](#switching-it-on)
2. [Telling your AI app about Muddie](#telling-your-ai-app-about-muddie)
3. [What the AI can do](#what-the-ai-can-do)
4. [What keeps it safe](#what-keeps-it-safe)
5. [Asking well](#asking-well)

## Switching it on

It is off until you switch it on. In Muddie, open **Settings** (Ctrl+comma,
Cmd+comma on a Mac), go to **General**, and switch on **Let an AI set up
Muddie**. Switch it off the same way whenever you like.

Muddie only listens while it is open and the switch is on.

## Telling your AI app about Muddie

Your AI app starts a small helper, `muddie --mcp`, which passes what the AI
asks on to the Muddie you have open. Add Muddie to the app's MCP servers,
with the path to Muddie on your system:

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

| It can | With the tools |
|---|---|
| Read and change the settings: theme, language, speech, sounds… | `settings_get`, `settings_set` |
| Read every shortcut and give one other keys | `shortcuts_get`, `shortcut_set` |
| Read and change the rules: triggers, aliases, macros, timers, gauges | `rules_get`, `rules_set` |
| List, read and write your scripts | `scripts_list`, `script_read`, `script_write` |
| See the plugins and switch them on or off | `plugins_list`, `plugin_switch` |

Rules, scripts and plugins are those of the session on screen, in its
profile.

## What keeps it safe

- **Off until you switch it on.** And only while Muddie is open.
- **From your computer only.** Muddie listens on this computer alone, and
  only to who has the key it leaves in your configuration folder, which only
  your user can read.
- **Checked as if you did it.** Settings that do not exist, keys a shortcut
  cannot have, rules that cannot be read, and scripts that do not compile are
  refused, with why, and nothing changes.
- **Said aloud.** Each change is told to you, as "An AI changed the rules.",
  and kept among the messages under the bell.
- **Scripts stay in your scripts folder.** A script cannot be written
  anywhere else.

## Asking well

The AI does better when it knows how Muddie's scripts work. Give it the
reference, [scripting.md](scripting.md), or point it at
`https://github.com/midnattsol/muddie/blob/main/docs/scripting.md`. Then:

- Say what you want, not how: "when my life is under 30 %, say it, cutting
  in".
- Ask it to read before it changes: "look at my rules first".
- Ask it to tell you what it changed, and try it in the game.

If something is not as you wanted, ask it to put it back: it can read what
there is and change it again.
