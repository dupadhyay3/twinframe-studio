# Development Plan: TwinFrame Studio

> **Made by a streamer, for streamers.**

Version 0.1, 23 December 2026. Based on `requirements.md`. Rust, `libobs`, Qt Quick, open source (GPL v2 or later).

**Phases**

- **Phase 1:** first release, all P0 requirements, including built-in plugin support.
- **Phase 2:** plugin testing and fixes, then P1 features.
- **Phase 3:** P2 features.

Dates are not set. Add them after M0, when team size and the hardest technical risks are known.

## 1. Proposed code layout

| Folder | Contents |
|---|---|
| `crates/obs-sys` | Generated bindings to `libobs` |
| `crates/obs` | Safe Rust wrapper; all `unsafe` code stays in these two crates |
| `crates/core` | Scenes, layout groups, outputs, settings, profiles |
| `crates/frontend-api` | OBS frontend API for plugins |
| `crates/app` | Application and UI logic |
| `ui/` | QML screens and components |
| `bridge/` | Small C++ layer for Qt |
| `vendor/obs-studio` | OBS source, pinned to a release tag |

## 2. Phase 1 milestones

Work through them in order. A milestone is done when its exit test passes on both Windows and macOS.

### M0. Prove the approach

- Build `libobs` (pinned to the 33.0 release) on Windows and macOS.
- Call it from Rust: start, show a preview, record one screen.
- Embed the preview in a Qt window driven from Rust.
- Load one third-party plugin that has its own dock.
- Create two canvases (16:9 and 9:16) and record both.
- Benchmark OBS 33.0 on the i3 PC, a mid-range PC and a Mac.
- Design the main screen at wide and narrow sizes.

**Covers:** TEC-01 to TEC-05, PLG-00.
**Exit test:** all of the above works. If the plugin dock or Qt Quick mix fails, change the UI approach before M1.

### M1. Engine and project setup

- Automated builds and tests on both platforms.
- Safe wrapper for sources, scenes, encoders and outputs.
- Settings, profiles, scene collections, logs and crash reports.

**Covers:** UX-03, UX-11, SRC-01.
**Exit test:** create, save and reload a scene collection.

### M2. Sources, video and audio

- Capture sources, media, text, image and browser sources.
- Transforms, groups, undo, filters and transitions.
- Mixer, audio filters, monitoring, push-to-talk, recording tracks.

**Covers:** SRC-02 to SRC-07, SRC-09, VID-01 to VID-03, AUD-01 to AUD-05, AUD-08.
**Exit test:** build a game scene with webcam, overlay and microphone.

### M3. Recording and streaming

- Hardware and x264 encoders.
- Recording, replay buffer, RTMP/RTMPS, reconnect, dynamic bitrate.
- Several destinations at once.

**Covers:** OUT-01 to OUT-06, OUT-08.
**Exit test:** 60-minute stream and recording with audio in sync.

### M4. Horizontal and vertical

- Scene model with two layout groups and one audio mix.
- Per-group source lists, linking and manual editing.
- Separate outputs that start, stop and fail independently.

**Covers:** SRC-13, ORI-01 to ORI-05, ORI-07 to ORI-11, ORI-13, ORI-14, EDT-01 to EDT-05, EDT-08, EDT-10 to EDT-12.
**Exit test:** selecting a scene changes both live outputs together; layouts survive restart.

### M5. Plugin support

- Module loading, frontend API, docks and menus.
- Matching Qt version, OBS plugin folders, plugin manager, safe mode.
- Include `obs-websocket` and `obs-browser`.

**Covers:** PLG-01 to PLG-05, PLG-08 to PLG-11, PLG-13, UX-08.
**Exit test:** a plugin with a dock installs, loads and works unchanged.

### M6. User interface

The UI is built during M2 to M5. This milestone completes and polishes it.

- New visual design, responsive layout, display scaling.
- Guided setup, simple mode, live status, clear errors.
- Hotkeys and import from OBS.

**Covers:** UI-01 to UI-06, UI-09 to UI-14, UX-01, UX-02, UX-04.
**Exit test:** a new user goes live in under 5 minutes; no clipped controls at 1280x720 or 200% scaling.

### M7. Performance, low-end and release

- Lazy loading, reduced-rate preview, GPU selection, stats.
- Low-end preset and frame-drop fallback.
- Installers, signing, notarisation, licence files and source release.

**Covers:** LOW-01 to LOW-05, PERF-01, PERF-02, UX-10, PLT-01, PLT-02, PLT-05.
**Exit test:** the acceptance list in `requirements.md`, with benchmarks against OBS published.

### Build phases

Work order towards the first version that can be installed and tried. Each phase ends with a commit. Exit tests of M0 to M7 that need Windows, macOS or real hardware stay open until they are checked there.

| Phase | Result | Milestones | Status |
|---|---|---|---|
| A | Scene model with two layouts, undo, settings, saving | M1, M4 | Done |
| B | Engine: two canvases, shared sources, one audio mix, recording and streaming | M0, M3, M4 | Done on Linux |
| C | Interface: scenes, sources, previews, mixer, settings, Go Live and Record, first setup, shortcuts, log, plugins | M2, M6 | Done on Linux |
| D | Installable builds for Windows and macOS | M7 | Done: built, started and checked by GitHub Actions. Not signed, and not tried by a person |
| E | The other P0 features: groups and nested scenes (SRC-06), several recording tracks (AUD-05), browser source (SRC-05), remote control (UX-08), import of OBS profiles (UX-04), searchable settings (UI-04) | M2, M5, M6 | Done on Linux, except the browser source, which Linux builds do not have |
| F | Recording and streaming extras: pause, new file, chapters, stream delay, SRT and WHIP (OUT-07, OUT-09, OUT-10, OUT-12) | Phase 2 | Done on Linux, except WHIP, which Linux builds do not have |
| G | Studio Mode (VID-04, EDT-09), a transition per scene (VID-10), show and hide transitions (SRC-12), undo per layout (EDT-06) | Phase 2 | Done on Linux |
| H | Window: light theme and text size (UI-07), compact view (UI-15), panel sizes and layout reset (UI-08), command palette (UX-06) | Phase 2 | Done on Linux; the panels do not float (decision 36) |
| I | Performance: cost per source and plugin (UX-07), long test (LOW-06) | Phase 2 | Done on Linux |
| J | Virtual camera (VID-06), update checker (UX-12) | Phase 2 | Done; on Windows the camera is installed and removed by GitHub Actions, but no app has shown its picture yet |
| K | Chat and other web pages in docks (custom browser docks) | Phase 2 | Tested on Windows and macOS by GitHub Actions |
| L | Slideshow, the other filters and transitions, ducking (SRC-08, VID-08, VID-09, AUD-07, AUD-09) | Phase 2 | Done on Linux |
| M | Lua and Python scripts (UX-09, PLG-12); settings, texts and icons of plugins (PLG-02, PLG-10) | Phase 2 | Tested on Windows and macOS by GitHub Actions |
| N | Crash reports, a notice after a crash, and one copy at a time (UX-11) | Phase 2 | Tested on Windows and macOS by GitHub Actions |
| O | Screenshots, full-screen layouts, and clicking in web page sources (SRC-05, UX-02) | Phase 2 | Tested on Windows and macOS by GitHub Actions |
| P | Long sessions: no sleep, disk space, files that are gone (UI-04) | Phase 2 | Tested on Windows and macOS by GitHub Actions |
| Q | Managing profiles and scene collections, more of the plugin interface (UX-03, PLG-02) | Phase 2 | Tested on Windows and macOS by GitHub Actions |
| R | Export and import of scene collections, copies of the settings (SRC-01, acceptance 2) | Phase 2 | Tested on Windows and macOS by GitHub Actions |
| S | Quality and format of recordings (OUT-01, OUT-03) | Phase 2 | Done on Linux with x264; HEVC and AV1 need real graphics cards |
| T | Changes of remote controls and plugins to scenes, sources and filters (UX-08, PLG-02) | Phase 2 | Tried by hand on Linux with `obs-websocket`; its test runs on Linux only |
| U | User guide, list of tested plugins (PLG-06), VST 2 (AUD-06), level meters (AUD-01) | Phase 2 | Tested on Windows and macOS by GitHub Actions. Plugins from others need real computers |
| V | Icon and version details of the app (PLT-05) | Phase 2 | Tested on Windows and macOS by GitHub Actions |
| W | Zoom and lock of the previews, menus on the right mouse button, copies of sources, filters and scenes (EDT-01, SRC-01) | M4 | Tried by hand on Linux, builds and starts on Windows and macOS by GitHub Actions; pinch on a Mac trackpad needs a real one |
| X | Sources and events of plugins, messages with a button to the fix (PLG-01, PLG-02, UI-04) | Phase 2 | Tested on Windows and macOS by GitHub Actions; the events were tried by hand on Linux |
| Y | Replay, camera, recording folder, video size and hotkey names by remote control (UX-08, PLG-02) | Phase 2 | Tested on Windows and macOS by GitHub Actions; 66 requests and 20 hotkey names of OBS were tried by hand on Linux. The slider between scenes (`SetTBarPosition`) does nothing |
| Z | Canvases of plugins (PLG-02), recordings with lossless sound (OUT-03), an hour of both streams at once (acceptance 3) | Phase 2 | Canvases tested on Windows and macOS by GitHub Actions; lossless sound tested on Linux. Both layouts at 720p30 went to local servers for 61 minutes on Linux: no frame lost by the network or encoder, steady memory, and no drift of the sound. A computer that people use still has to do the same |
| AA | Package for Ubuntu (PLT-06), capture on Wayland desktops, settings that sources tell only when saving (SRC-01) | Phase 2 | GitHub Actions installs the package in a clean Ubuntu 26.04 without a graphics card, starts it, and checks the window, web pages and recordings. Capture on a real Wayland desktop is still to try |
| AB | The list in `docs/improvements.md`: installers only, Windows on ARM, one audio setup, platform accounts, scheduled streams and one form for stream details (PLT-04, PLT-07, AUD-10, ACC-01 to ACC-07) | Phase 2 | In progress |

## 3. Phase 2

1. Test popular plugins on both platforms; publish pass or fail (PLG-06).
2. Fix failures and follow new OBS releases (PLG-14).
3. Try Lua and Python scripts that people use (PLG-12, UX-09).
4. Add the remaining P1 features.

## 4. Phase 3

P2 features, including Intel Mac if wanted.

## 5. Risks

| Risk | What to do |
|---|---|
| OBS plugins do not work with the new Rust frontend | Test in M0; follow the OBS frontend API closely |
| Qt Quick and plugin docks do not mix well | Test in M0; fall back to a Qt Widgets UI |
| Not much faster than OBS | Benchmark from M0 and at every milestone |
| Two 1080p60 streams overload weak PCs | Lower presets and automatic fallback |
| The scope is too large for a small team | Release recording and one-layout streaming as an early preview after M3 |
| OBS changes its internals | Pin a release tag; upgrade deliberately |

## 6. First tasks

1. Create the TwinFrame Studio repository with a GPL licence.
2. Build OBS Studio from source on Windows and macOS.
3. Create `obs-sys` and call `obs_startup` from Rust.
4. Run the OBS baseline on the i3 PC and save the numbers.
5. Sketch the main screen.
