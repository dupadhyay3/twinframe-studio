# Decisions

Technical choices made during development, newest last. `requirements.md` still wins if they disagree.

| # | Decision | Why |
|---|---|---|
| 1 | Pin OBS Studio 33.0.3, fetched by a script instead of a submodule | Newest 33.0 patch. This repository uses SHA-256 objects, so it cannot link to a SHA-1 commit |
| 2 | Generate the bindings with `bindgen` at build time | Struct layouts and enum types differ per platform |
| 3 | A `QMainWindow` hosts native preview windows, Qt Quick panels and plugin docks | Plugin docks need Qt Widgets (PLG-10). Proven on Linux; Windows and macOS still to check |
| 4 | Use the standard Qt 6.11.1 | Same version as OBS 33, whose own Qt build has no Qt Quick |
| 5 | Scene model in `crates/core`, without `libobs` | It can be tested without a GPU |
| 6 | A linked source is one source used by both layouts; unlinking copies it | Settings are shared exactly while linked (EDT-10) |
| 7 | Item positions use a fixed 1920x1080 or 1080x1920 canvas | Changing the output quality does not move anything |
| 8 | `crates/engine` applies the scene model to `libobs` | Keeps `libobs` out of the model and Qt out of the engine |
| 9 | The horizontal layout uses the main `libobs` canvas and the vertical one a second canvas | Plugins see the main canvas. Both add to the same audio mix, where `libobs` counts a source used twice only once (EDT-12) |
| 10 | Each canvas scales its own picture to the output quality | Scaling per encoder adds a canvas each time. That made audio fall behind the picture on a slow computer |
| 11 | Everything of one layout shares one video encoder, and all outputs share one audio encoder | Nothing is encoded twice. The recording has the quality of the stream |
| 12 | A layout has a list of destinations | Streams to several services at once (OUT-08) with separate start, stop and errors |
| 13 | The bitrate only adapts to the network when a layout has one destination and nothing else running | It would also lower the quality of everything that shares the encoder |
| 14 | Both layouts share one frame rate for now | ORI-09 asks for one per output; `libobs` can divide the rate per encoder later |
| 15 | Unlinking a camera makes a second source for the same device | Some cameras cannot be opened twice, so ORI-13 is only met while sources are linked. Open point |
| 16 | One full-window QML scene in a `QQuickWidget`, with the two previews as native windows above it, placed by QML | QML keeps full control of the layout, and `libobs` draws without copying frames. QML cannot draw over a preview, so dialogs cover the main screen and hide the previews |
| 17 | Rust sends changed state as JSON, and QML sends commands as JSON | One small, testable interface instead of many C functions. Levels go apart, 30 times a second |
| 18 | The `keyring` crate keeps stream keys: Windows Credential Manager, macOS Keychain, and the kernel key store on Linux | Keys never reach a file or log. A failed command is not logged, because its text can hold a key |
| 19 | Undo keeps copies of the whole collection and never changes the scene on air | Simple and safe; collections are small |
| 20 | Files are written on their own thread, one second after a change | A slow disk must not freeze the window (UI-14). Damaged files are renamed, not overwritten |
| 21 | Each canvas has its own transition, both started in the same frame | Both layouts change together (ORI-07), and `libobs` cannot draw one transition in two sizes at once |
| 22 | OBS scenes are read by our own importer in `crates/core` | OBS keeps this code in its window, which this app does not use. Items without a box are placed once their source has a size, because OBS does not save it |
| 23 | Open risk: `libobs` holds a lock while it draws, and the audio thread waits for it | Measured without a GPU: 10 to 30 ms of waiting for each 21 ms of sound, so sound ran up to 1.2 s late and then caught up. Files stay in sync, because timestamps are right, but a scene shown for less time than that can keep the old sound. To measure on the weakest test PC. More scenes inside scenes make it worse: with three streams, two recordings and a nested scene, sound fell behind without end here, and recordings waited for it when stopping. A graphics card holds the lock for far less time |
| 24 | The app looks for plugins itself instead of `obs_load_plugins` | It loads the same folders, but one plugin at a time: that gives the reason for each failure and tells which plugin made the app close. Plugins inside the folder of an installed OBS are included, without the parts of OBS itself |
| 25 | NSIS makes the Windows installer | Free, small, and its script can be checked on Linux. Signing needs a paid certificate, and notarisation a paid Apple account, so both are left out until the owner decides |
| 26 | A scene inside a scene is a source that names the scene | One entry works for both layouts: each shows the matching layout of the inner scene. Loops are refused in the model, because `libobs` would refuse them silently |
| 27 | Remote control is the unchanged `obs-websocket` module | Tools for OBS work as they are. It calls the frontend API from its own threads, so commands wait for the main thread and are not waited for: waiting could lock up both. It gets an empty stream service, so it can never read a stream key. It keeps its own password in its settings file, as in OBS. The app takes over what it changes directly in `libobs`: visibility, mute and volume |
| 28 | A group is a mark on ordinary items of one layout, not a `libobs` group | Each layout keeps its own groups (EDT-05), its items keep their own place, and leaving a group moves nothing. Plugins and remote control see the items without the group |
| 29 | The browser source is the unchanged `obs-browser` module, on Windows and macOS only | Its Chromium comes from the download server of OBS, with the checksum of the pinned release. It makes the download much larger. On macOS the app needs the `NSApplication` class that Chromium expects, and helper programs named after the app |
| 30 | A recording has its own audio encoders, and its own video encoder only if the user asks for it | A pause stops an encoder, and all that uses it. Encoding sound again costs little; encoding the picture again would hurt a weak computer. Without the setting, a recording can pause only while nothing else runs. This changes decision 11 |
| 31 | No separate remux step | OUT-09 asks for a remux to MP4. Recordings are already Hybrid MP4: normal MP4 when they end, and readable after a crash |
| 32 | The start of a server address decides the protocol: `rtmp`, `srt`, `rist`, or `https` for WebRTC | No extra setting to choose or get wrong. A layout with a WebRTC channel is encoded without B-frames, for everything that shares the encoder, and WebRTC gets Opus sound of its own |
| 33 | In Studio Mode a copy of the scene stays on air | The scene itself can then change freely, in both layouts. Its sources are shared, so their settings and sound still change at once, as in OBS. The previews show either the edited scene or what is on air, because four previews would cost a weak computer too much |
| 34 | An undo step keeps the collection from before and after a change, and only the difference is taken back | Each layout can go back on its own (EDT-06), and changes by plugins in between stay. A change that touches both layouts, or things they share, is a step in both. This refines decision 19 |
| 35 | Qt draws the interface in software on every system | With Direct3D 11 the window stayed blank on the test computer of GitHub Actions, and with OpenGL Qt crashes. The interface is flat and changes little, so this costs little processor time, and it leaves the graphics card to the game, the previews and the encoder. `libobs` still draws the previews on the graphics card |
| 36 | The panels of the app resize but do not become docks; docks are for plugins | Pages such as the settings cover the panels, and one QML scene keeps start-up and memory low. A drag, the compact view and a reset give most of what UI-08 asks for. To be decided with the owner: whether the panels must also float |
