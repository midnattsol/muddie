# Configurar Muddie con una IA

English: [ai.md](ai.md).

Puedes pedirle a una IA que configure Muddie por ti, con tus palabras:
"léeme la vida solo cuando baje del 30 %", "créame un perfil para Reinos de Leyenda", "ponle Ctrl+Mayús+P a la paleta",
"hazme una macro que mande *sur* con el 2 del teclado numérico", "escríbeme
un script que me avise cuando llegue un telepático", "baja los sonidos de
combate al 40". La IA cambia Muddie
mientras está abierto, igual que lo harías tú, y Muddie comprueba cada
cambio y te lo dice en voz alta.

Funciona con cualquier aplicación de IA que use herramientas por MCP, el
Model Context Protocol: Claude Desktop, Claude Code y muchas otras.

## Índice

1. [Activarlo](#activarlo)
2. [Presentarle Muddie a tu aplicación de IA](#presentarle-muddie-a-tu-aplicación-de-ia)
3. [Qué puede hacer la IA](#qué-puede-hacer-la-ia)
   - [Plugins propios](#plugins-propios)
4. [Qué lo hace seguro](#qué-lo-hace-seguro)
5. [Cómo pedírselo bien](#cómo-pedírselo-bien)

## Activarlo

Está apagado hasta que lo enciendas. En Muddie, abre **Ajustes** (Ctrl+coma,
Cmd+coma en Mac), ve a **IA** y activa **Dejar que una IA configure
Muddie**. Apágalo igual cuando quieras. Debajo:

- **Que solo mire** deja que la IA lea tus ajustes, reglas, scripts y
  plugins, sin cambiar nada.
- **Dejar que escriba plugins** le deja hacer plugins propios (mira
  [Plugins propios](#plugins-propios)). Está apagado hasta que lo enciendas.

Muddie solo escucha mientras está abierto y el interruptor encendido.

## Presentarle Muddie a tu aplicación de IA

Tu aplicación de IA arranca un pequeño ayudante, `muddie --mcp`, que le pasa
al Muddie que tienes abierto lo que pide la IA. Lo más fácil para
presentárselo está en esa misma página **IA**: elige tu aplicación en **Tu
aplicación de IA** (Claude Code, Codex, opencode, Claude Desktop, Cursor,
Antigravity, Pi u Otra), y **Copiar lo que necesita** copia justo lo que
esa aplicación pide, con la ruta de este mismo Muddie. Su descripción te
dice dónde va: un comando que pegar en una terminal, o unas líneas para el
archivo de ajustes de la aplicación.

A mano, añade Muddie a los servidores MCP de la aplicación, con la ruta de
Muddie en tu sistema:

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

**Cursor** y **Antigravity** admiten esas mismas líneas, cada uno en su
archivo: `~/.cursor/mcp.json`, y el `mcp_config.json` de Antigravity (en el
panel del agente: MCP Servers, Manage MCP Servers, View raw config). **Pi**
no trae MCP de serie: con una extensión para ello, como pi-mcp-adapter, van
en `~/.pi/agent/mcp.json`.

En **Claude Code** o **Codex**, en una terminal:

```
claude mcp add muddie -- ~/.local/bin/muddie --mcp
codex mcp add muddie -- ~/.local/bin/muddie --mcp
```

En **opencode**, en `~/.config/opencode/opencode.json`:

```json
{
  "$schema": "https://opencode.ai/config.json",
  "mcp": {
    "muddie": {
      "type": "local",
      "command": ["/home/tu-usuario/.local/bin/muddie", "--mcp"],
      "enabled": true
    }
  }
}
```

Otras aplicaciones piden lo mismo: el comando, que es la ruta de Muddie, y su
argumento, `--mcp`.

## Qué puede hacer la IA

Cada cosa se hace de una sola forma, y las herramientas se llaman igual:
`_list` para ver lo que hay, `_get` para leer una cosa, y `_set` para
cambiarla o crearla. Las cosas se quitan con `_remove`: una regla con `rule_remove`, un script
con `script_remove`; una variable, poniéndola a `null`. Los perfiles solo
los quitas tú.

| Puede | Con las herramientas |
|---|---|
| Leer la referencia de este mismo Muddie: la API de scripts, sus tipos y cómo hacer un plugin | `reference_get` |
| Ver y cambiar los ajustes: tema, idioma, voz, sonidos… | `settings_get`, `settings_set` |
| Ver todos los atajos y ponerle otras teclas a uno | `shortcuts_list`, `shortcut_set` |
| Ver, cambiar y crear perfiles: servidor, puerto, personaje, codificación, reconexión, registros… | `profiles_list`, `profile_get`, `profile_set` |
| Ver, cambiar, añadir y quitar reglas, de una en una: triggers, alias, macros, temporizadores, indicadores | `rules_list`, `rule_get`, `rule_set`, `rule_remove` |
| Ver, leer, escribir y quitar tus scripts, y así montar tus propios módulos | `scripts_list`, `script_get`, `script_set`, `script_remove` |
| Leer las últimas líneas de la pantalla, para escribir triggers que coincidan con lo que llega de verdad | `output_get` |
| Ver y cambiar tus variables | `variables_list`, `variable_set` |
| Ver los plugins y encenderlos o apagarlos | `plugins_list`, `plugin_set` |
| Ver lo que un plugin te deja elegir, y cambiarlo: un modo, el volumen de un grupo de sonidos… | `plugin_get`, `plugin_setting_set` |
| Ver los sonidos que hay, para que los scripts los toquen | `sounds_list` |
| Probar un poco de Luau, para ver qué da, antes de escribirlo en un script | `luau_run` |

Las reglas, los scripts, las variables, los plugins y los sonidos son los de
la sesión que tienes en pantalla, en su perfil.

### Plugins propios

Un plugin es una carpeta de scripts con un `plugin.toml` al lado, que dice
cómo se llama y qué necesita (mira [Cómo hacer un plugin](plugins.es.md)). Con
**Dejar que escriba plugins** encendido, la IA escribe uno con el mismo
`script_set`, bajo `plugins/` y el nombre del plugin:

- `plugins/Mi plugin/plugin.toml`, lo que dice de sí mismo;
- `plugins/Mi plugin/Mi plugin.luau`, y cualquier otro script que ejecute;
- `plugins/Mi plugin/lib/nombre.luau`, sus módulos;
- `plugins/Mi plugin/rules.toml`, sus reglas, si tiene.

Cada archivo se comprueba como Muddie comprueba los de un plugin oficial, y
los scripts vuelven a ejecutarse, así que un cambio se prueba al momento.
Luego la IA lo enciende con `plugin_set`, como cualquier otro. Con
`script_remove` quita uno de sus archivos, y con su `plugin.toml` el plugin
entero. Nunca escribe
en los plugins oficiales ni en los que instalaste desde git, y uno suyo no
puede llamarse como uno de esos. Sus plugins se guardan en la carpeta
`own-plugins`, junto a los ajustes de Muddie, listos para subirlos a un
repositorio git y compartirlos.

## Qué lo hace seguro

- **Apagado hasta que lo enciendas.** Y solo mientras Muddie está abierto.
- **Solo desde tu ordenador.** Muddie escucha solo en este ordenador, y solo
  a quien tiene la clave que deja en tu carpeta de configuración, que solo tu
  usuario puede leer.
- **Comprobado como si lo hicieras tú.** Ajustes que no existen, teclas que un
  atajo no puede tener, reglas que no se pueden leer y scripts que no compilan
  se rechazan, diciendo por qué, y no cambia nada.
- **Dicho en voz alta.** Cada cambio te lo dice, como "Una IA ha cambiado las
  reglas: macro Sur.", y queda entre los mensajes de la campana. Todo lo que
  pide la IA, hecho o rechazado, queda apuntado en `ai.log`, junto a los
  ajustes de Muddie: cuándo y qué herramienta, nunca lo que dio. **Abrir lo
  que pidió una IA**, en la página **IA**, lo abre.
- **En la sesión que quieres.** Lo que es de una sesión se hace en la que
  está en pantalla, o en la del perfil que nombre la IA; cada respuesta dice
  de cuál es.
- **Adónde conecta un perfil sigue siendo cosa tuya.** La IA no puede
  cambiar el servidor, el puerto ni el cifrado de un perfil que ya tienes,
  que es adonde va su contraseña.
- **La llave lo es todo.** Muddie deja una llave en tu carpeta de
  configuración para el ayudante; quien la tenga puede hacer todo lo que hace
  la IA. Que esa carpeta sea solo tuya. **Cambiar la llave**, en la página
  **IA**, deja fuera a quien tuviera la anterior; tu aplicación de IA no
  tiene que hacer nada, porque el ayudante la lee cada vez.
- **Solo tú le das paso.** La IA no puede encenderse a sí misma, ni ver tus
  contraseñas, que guarda el sistema.
- **Nunca tu contraseña en un script.** Muddie le dice a la IA, al empezar,
  que nunca escriba una contraseña en un script, una regla, una variable o
  un plugin: la contraseña de un perfil la guarda el sistema y la manda
  Muddie.
- **Los scripts se quedan en tu carpeta de scripts,** y el Luau que corre la
  IA está encerrado, como todos los scripts: no llega a tus archivos. Pero
  puede hacer lo que hace un script: mandar al juego, cambiar el mapa, poner
  tus variables. Cada vez se te avisa.

## Cómo pedírselo bien

La IA lee la referencia del propio Muddie, de la misma versión que tienes,
con `reference_get`: no tienes que darle nada. Y luego:

- Dile lo que quieres, no cómo: "cuando mi vida baje del 30 %, dímelo,
  cortando lo que se esté diciendo".
- Pídele que mire antes de cambiar: "mira primero mis reglas".
- Pídele que te diga qué ha cambiado, y pruébalo en el juego.

Si algo no queda como querías, pídele que lo deshaga: puede leer lo que hay y
volver a cambiarlo.
