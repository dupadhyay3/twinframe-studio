# Plugins for OBS Studio

TwinFrame Studio loads plugins that are made for OBS Studio 33. Support is experimental: the list below shows what was tested (PLG-06).

## Install one

Use the installer of the plugin, or unpack it into the plugin folder. **Settings, Plugins** opens this folder, lists every plugin that was found, and says why one does not run.

| System | Folder |
|---|---|
| Windows | `C:\ProgramData\obs-studio\plugins`, and the plugins inside an installed OBS Studio |
| macOS | `~/Library/Application Support/obs-studio/plugins` |
| Ubuntu | `~/.config/obs-studio/plugins` |

Restart the app afterwards. A plugin that makes the app close is turned off at the next start.

## What works differently

- Docks of plugins appear beside the main screen and in the **Docks** menu.
- Plugins see both layouts as canvases of OBS. A plugin that does not know canvases works on the horizontal one.
- Changes that a plugin makes to scenes, sources and filters are saved, and can be undone.
- A plugin can add canvases of its own. The app does not save them with your scenes.
- Not supported yet: the slider for transitions by hand, own entries in the undo list, and copying sources through the plugin interface.

## Tested

"Automatic" means that GitHub Actions checks it for every change, on computers without a graphics card. "By hand" means that somebody used it.

| Plugin | Version | Windows | macOS | Linux | How |
|---|---|---|---|---|---|
| Remote control (`obs-websocket`), included | OBS 33.0.3 | Loads | Loads | Works | By hand on Linux, with requests that read, switch, add, change and delete |
| Web pages (`obs-browser`), included | OBS 33.0.3 | Works | Loads | Not included | Automatic: a page is drawn, clicked and recorded |
| Scripts (`frontend-tools`), included | OBS 33.0.3 | Works with Lua | Works with Lua | Works with Lua | Automatic. Python was tried on Linux only |
| VST 2 filters (`obs-vst`), included | OBS 33.0.3 | Not tested | Not tested | Works | By hand on Linux with a small effect made for the test: its sound, and its window. VST 3 is not supported, as in OBS 33 |
| Test dock (`bridge/tests/test-dock`) | This repository | Works | Works | Works | Automatic: a dock, events, screenshots, saving, background work |

No plugin from outside this repository has been tested yet. If you try one, please [tell us](https://github.com/dupadhyay3/twinframe-studio/issues) its name and version, your system, and whether it worked.
