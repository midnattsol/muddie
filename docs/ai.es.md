# Configurar Muddie con una IA

English: [ai.md](ai.md).

Puedes pedirle a una IA que configure Muddie por ti, con tus palabras:
"léeme la vida solo cuando baje del 30 %", "ponle Ctrl+Mayús+P a la paleta",
"hazme una macro que mande *sur* con el 2 del teclado numérico", "escríbeme
un script que me avise cuando llegue un telepático". La IA cambia Muddie
mientras está abierto, igual que lo harías tú, y Muddie comprueba cada
cambio y te lo dice en voz alta.

Funciona con cualquier aplicación de IA que use herramientas por MCP, el
Model Context Protocol: Claude Desktop, Claude Code y muchas otras.

## Índice

1. [Activarlo](#activarlo)
2. [Presentarle Muddie a tu aplicación de IA](#presentarle-muddie-a-tu-aplicación-de-ia)
3. [Qué puede hacer la IA](#qué-puede-hacer-la-ia)
4. [Qué lo hace seguro](#qué-lo-hace-seguro)
5. [Cómo pedírselo bien](#cómo-pedírselo-bien)

## Activarlo

Está apagado hasta que lo enciendas. En Muddie, abre **Ajustes** (Ctrl+coma,
Cmd+coma en Mac), ve a **General** y activa **Dejar que una IA configure
Muddie**. Apágalo igual cuando quieras.

Muddie solo escucha mientras está abierto y el interruptor encendido.

## Presentarle Muddie a tu aplicación de IA

Tu aplicación de IA arranca un pequeño ayudante, `muddie --mcp`, que le pasa
al Muddie que tienes abierto lo que pide la IA. Añade Muddie a los servidores
MCP de la aplicación, con la ruta de Muddie en tu sistema:

| Sistema | Ruta de Muddie |
|---|---|
| Windows | `%LOCALAPPDATA%\Programs\Muddie\muddie.exe` |
| macOS | `/Applications/Muddie.app/Contents/MacOS/muddie` |
| Linux | `~/.local/bin/muddie` |

En **Claude Desktop**, en su archivo de ajustes (`claude_desktop_config.json`),
en Linux por ejemplo:

```json
{
  "mcpServers": {
    "muddie": {
      "command": "/home/tu-usuario/.local/bin/muddie",
      "args": ["--mcp"]
    }
  }
}
```

En **Claude Code**, en una terminal:

```
claude mcp add muddie -- ~/.local/bin/muddie --mcp
```

Otras aplicaciones piden lo mismo: el comando, que es la ruta de Muddie, y su
argumento, `--mcp`.

## Qué puede hacer la IA

| Puede | Con las herramientas |
|---|---|
| Ver y cambiar los ajustes: tema, idioma, voz, sonidos… | `settings_get`, `settings_set` |
| Ver todos los atajos y ponerle otras teclas a uno | `shortcuts_get`, `shortcut_set` |
| Ver y cambiar las reglas: triggers, alias, macros, temporizadores, indicadores | `rules_get`, `rules_set` |
| Ver, leer y escribir tus scripts | `scripts_list`, `script_read`, `script_write` |
| Ver los plugins y encenderlos o apagarlos | `plugins_list`, `plugin_switch` |

Las reglas, los scripts y los plugins son los de la sesión que tienes en
pantalla, en su perfil.

## Qué lo hace seguro

- **Apagado hasta que lo enciendas.** Y solo mientras Muddie está abierto.
- **Solo desde tu ordenador.** Muddie escucha solo en este ordenador, y solo
  a quien tiene la clave que deja en tu carpeta de configuración, que solo tu
  usuario puede leer.
- **Comprobado como si lo hicieras tú.** Ajustes que no existen, teclas que un
  atajo no puede tener, reglas que no se pueden leer y scripts que no compilan
  se rechazan, diciendo por qué, y no cambia nada.
- **Dicho en voz alta.** Cada cambio te lo dice, como "Una IA ha cambiado las
  reglas.", y queda entre los mensajes de la campana.
- **Los scripts se quedan en tu carpeta de scripts.** No se puede escribir un
  script en ningún otro sitio.

## Cómo pedírselo bien

La IA lo hace mejor si sabe cómo funcionan los scripts de Muddie. Dale la
referencia, [scripting.es.md](scripting.es.md), o indícale
`https://github.com/midnattsol/muddie/blob/main/docs/scripting.es.md`. Y
luego:

- Dile lo que quieres, no cómo: "cuando mi vida baje del 30 %, dímelo,
  cortando lo que se esté diciendo".
- Pídele que mire antes de cambiar: "mira primero mis reglas".
- Pídele que te diga qué ha cambiado, y pruébalo en el juego.

Si algo no queda como querías, pídele que lo deshaga: puede leer lo que hay y
volver a cambiarlo.
