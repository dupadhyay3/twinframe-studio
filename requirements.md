# Requirements: TwinFrame Studio

> **Made by a streamer, for streamers.**

Version 0.1, 23 December 2026. Open source (GPL v2 or later). Built on `libobs`. Baseline: OBS Studio 33.0.

**Priorities:** P0 = first release, P1 = next, P2 = later.

## 1. Goals

- All OBS Studio features, delivered in priority order.
- Built in Rust.
- Much faster than OBS Studio, with 1080p 60 fps streaming on modest PCs.
- Build plugin support in Phase 1 and verify it in Phase 2, for all OBS plugins built for the same OS, CPU and compatible OBS version.
- A new-generation UI that is clean and easy to use.
- Horizontal, vertical, or both at once, from the same scenes and audio.

## Technology: Rust

| ID | Requirement | Priority |
|---|---|---|
| TEC-01 | All new application code is written in Rust: scene model, layouts, outputs, settings and UI logic | P0 |
| TEC-02 | Reuse `libobs` and OBS modules (C and C++) through a Rust binding layer, to keep plugin support | P0 |
| TEC-03 | Limit C++ to a small bridge for Qt and the plugin frontend API | P0 |
| TEC-04 | Keep `unsafe` Rust inside the binding layer, with review and tests | P0 |
| TEC-05 | Catch Rust panics at every C boundary so they cannot unwind into plugins | P0 |

A pure-Rust engine is not planned: OBS plugins are compiled against `libobs`, so replacing it would break them.

## 2. Platforms

| ID | Requirement | Priority |
|---|---|---|
| PLT-01 | Windows 10 (version 22H2) and Windows 11, x64 | P0 |
| PLT-02 | macOS 26 and later, Apple Silicon | P0 |
| PLT-03 | macOS 26 on the Intel Macs it supports | P2 |
| PLT-04 | Windows 11 on ARM64 | P1 |
| PLT-05 | Signed installers; macOS notarisation and permission prompts | P0 |
| PLT-06 | Ubuntu 26.04 and later, x64, as a `.deb` package | P1 |
| PLT-07 | Downloads are installers, not ZIP files: `.exe`, `.dmg` and `.deb` | P1 |

Notes: Microsoft ended standard Windows 10 support in October 2025, so keep it in the test matrix deliberately. macOS 26 still runs on some Intel Macs; decide whether PLT-03 is wanted.

## 3. User interface

| ID | Requirement | Priority |
|---|---|---|
| UI-01 | One main window: scenes, previews, audio mixer, Go Live and Record | P0 |
| UI-02 | First stream in under 5 minutes for a new user, using guided setup | P0 |
| UI-03 | Simple mode by default; advanced settings on demand | P0 |
| UI-04 | Plain-language labels, searchable settings, clear error messages with a fix | P0 |
| UI-05 | Always-visible live status: on air, recording, bitrate, dropped frames | P0 |
| UI-06 | Horizontal and vertical previews side by side, or one at a time | P0 |
| UI-07 | Light and dark themes, keyboard navigation, scalable text | P1 |
| UI-08 | Dockable panels with a one-click layout reset | P1 |
| UI-09 | A new, clean visual design: one consistent set of colours, type, spacing and icons, without a copy of the OBS layout | P0 |
| UI-10 | Responsive layout: works from a 1280x720 window to 4K and ultrawide, with no clipped or overlapping controls | P0 |
| UI-11 | Panels resize, collapse or stack as the window narrows; Go Live, Record and live status stay visible | P0 |
| UI-12 | Previews keep their aspect ratio; side by side when wide, tabs when narrow | P0 |
| UI-13 | Correct display scaling from 100% to 200%, including Retina and mixed-DPI monitors | P0 |
| UI-14 | Feels immediate: visible response to a click within 100 ms, and no UI freeze while devices or streams start | P0 |
| UI-15 | Compact view for small laptop screens or a second monitor | P1 |

Proposed technology: Qt Quick (QML) driven from Rust (for example with CXX-Qt), with a Qt Widgets main window for OBS plugin docks and dialogs. Prove this mix in the first prototype.

## 4. Horizontal and vertical streaming

### 4.1 Model

A **scene** is one item in the scene list. It holds two layout groups and one audio mix:

```
Scene 1
├── Horizontal group (16:9)  own source list and arrangement
├── Vertical group (9:16)    own source list and arrangement
└── Audio                    one mix for both outputs
```

- The two groups can have completely different sources.
- A source can also be linked into both groups, for example one camera. A linked source shares its settings and filters; position, size, crop, order and visibility stay separate.
- A source can be unlinked to give one layout its own settings and filters.
- In multi-layout streaming, selecting a scene changes both outputs at once.

### 4.2 Requirements

| ID | Requirement | Priority |
|---|---|---|
| ORI-01 | Output mode: horizontal only, vertical only, or both | P0 |
| ORI-02 | Each scene saves a horizontal group and a vertical group | P0 |
| ORI-03 | Editing one layout does not change the other | P0 |
| ORI-04 | Each layout group has its own source list; the two can differ completely | P0 |
| ORI-05 | Removing a source from one group leaves the other unchanged, with undo | P0 |
| ORI-06 | "Create vertical from horizontal" places sources automatically for later adjustment | P1 |
| ORI-07 | One scene switch applies to both outputs at the same moment | P0 |
| ORI-08 | The same audio mix, sync and mute state feed both outputs | P0 |
| ORI-09 | Each output has its own destination, stream key, resolution, frame rate and bitrate | P0 |
| ORI-10 | Start and stop each output separately or together | P0 |
| ORI-11 | A failure on one output does not stop the other | P0 |
| ORI-12 | Record horizontal, vertical or both | P1 |
| ORI-13 | A camera or capture device is opened once and reused by both layouts | P0 |
| ORI-14 | Importing an OBS scene collection fills the horizontal layout | P0 |

### 4.3 Manual layout editing

Both layouts can be built and edited by hand, each on its own canvas.

| ID | Requirement | Priority |
|---|---|---|
| EDT-01 | Edit either layout directly: drag, resize, crop, rotate and reorder sources | P0 |
| EDT-02 | Build either layout from an empty canvas; neither depends on the other | P0 |
| EDT-03 | Add a source to the group being edited; optionally link it into the other | P0 |
| EDT-04 | Remove a source from one group, or delete the whole scene with both groups | P0 |
| EDT-05 | Each layout has its own visibility, lock, snapping, guides and grouping | P0 |
| EDT-06 | Separate undo and redo history for each layout | P1 |
| EDT-07 | Copy a source's position and size from one layout to the other, only on request | P1 |
| EDT-08 | Automatic placement (ORI-06) never overwrites a manual layout without confirmation | P0 |
| EDT-09 | Edit a layout off air in Studio Mode, then push it live | P1 |

Linked sources share settings and filters. Unlinked copies are independent, while the camera or capture device is still opened only once.

| ID | Requirement | Priority |
|---|---|---|
| EDT-10 | Link and unlink a source between the two groups | P0 |
| EDT-11 | Sources panel shows the group being edited and marks linked sources | P0 |
| EDT-12 | Audio from sources in either group joins the scene's single mix; a source used twice is heard once | P0 |

### 4.4 Design notes

- `libobs` has a canvas API with separate video settings per canvas. Use one canvas per orientation.
- The app needs its own scene model linking the two canvas scenes to shared sources.
- Existing OBS plugins may only see the horizontal canvas. Test this.
- Both outputs means two video encodes and about double the upload.

## 5. Features

### Scenes and sources

| ID | Requirement | Priority |
|---|---|---|
| SRC-01 | Unlimited scenes and scene collections | P0 |
| SRC-02 | Display, window and game capture | P0 |
| SRC-03 | Webcam and capture card input | P0 |
| SRC-04 | Image, text, colour and media file sources | P0 |
| SRC-05 | Browser source (CEF) | P0 |
| SRC-06 | Groups, nested scenes, transform, crop, snapping | P0 |
| SRC-07 | Undo and redo | P0 |
| SRC-08 | Image slideshow | P1 |
| SRC-09 | Application audio capture source | P0 |
| SRC-10 | VLC playlist source | P2 |
| SRC-11 | Blackmagic DeckLink input and output | P2 |
| SRC-12 | Show and hide transitions per source | P1 |
| SRC-13 | Multiple canvases (for example 16:9 and 9:16) | P0 |

### Video

| ID | Requirement | Priority |
|---|---|---|
| VID-01 | GPU compositing: Direct3D 11 (Windows); Metal and OpenGL (macOS) | P0 |
| VID-02 | Filters: chroma key, colour correction, crop, mask, scaling | P0 |
| VID-03 | Transitions: cut, fade, swipe, stinger | P0 |
| VID-04 | Studio Mode (preview and program) | P1 |
| VID-05 | HDR workflows | P1 |
| VID-06 | Virtual camera | P1 |
| VID-07 | Multiview and projectors | P2 |
| VID-08 | Filters: LUT, sharpen, scroll, render delay | P1 |
| VID-09 | Transitions: slide, fade to colour, luma wipe | P1 |
| VID-10 | Per-scene transition override | P1 |

### Audio

| ID | Requirement | Priority |
|---|---|---|
| AUD-01 | Mixer with per-source volume, mute, meters | P0 |
| AUD-02 | Desktop, app and microphone capture | P0 |
| AUD-03 | Filters: noise suppression, gate, compressor, limiter, gain | P0 |
| AUD-04 | Monitoring and sync offset | P0 |
| AUD-05 | Multiple recording tracks | P0 |
| AUD-06 | VST 2.x and VST3 plugin filters | P1 |
| AUD-07 | Filters: expander, upward compressor, 3-band EQ, invert polarity | P1 |
| AUD-08 | Push-to-talk and push-to-mute | P0 |
| AUD-09 | Audio ducking (sidechain) | P1 |
| AUD-10 | One audio setup for horizontal, vertical and both: a microphone or desktop sound is chosen once and never heard twice | P1 |

### Recording and streaming

| ID | Requirement | Priority |
|---|---|---|
| OUT-01 | Hardware encoding: NVENC, AMD AMF, Intel QSV, Apple VideoToolbox | P0 |
| OUT-02 | Software encoding (x264) | P0 |
| OUT-03 | Hybrid MP4/MOV recording | P0 |
| OUT-04 | RTMP/RTMPS to YouTube, Twitch, Facebook, custom servers | P0 |
| OUT-05 | Replay buffer | P0 |
| OUT-06 | Auto reconnect and dynamic bitrate | P0 |
| OUT-07 | SRT and WHIP (WebRTC) | P1 |
| OUT-08 | Stream to several services at once (new) | P0 |
| OUT-09 | Automatic remux to MP4 and recording file splitting | P1 |
| OUT-10 | Chapter markers in recordings | P2 |
| OUT-11 | Multitrack video streaming | P2 |
| OUT-12 | Stream delay | P1 |

### Accounts of streaming platforms

| ID | Requirement | Priority |
|---|---|---|
| ACC-01 | Sign in with the browser to Twitch, YouTube, Kick and Restream; stream without copying a key | P1 |
| ACC-02 | Accounts stay in the credential store, and signing out removes them | P1 |
| ACC-03 | Each platform has its icon: also Facebook and Instagram, which open their website for the stream key | P1 |
| ACC-04 | Restream over WHIP with its address alone: no bearer token, H.264 and Opus | P1 |
| ACC-05 | List upcoming streams of YouTube and Restream with title, picture and time; pick one and go live to it | P1 |
| ACC-06 | One form for title, description, category, tags, language, picture, privacy and time; each platform gets only the fields that it knows | P1 |
| ACC-07 | Show the Twitch schedule; picking an entry fills in title and category | P1 |

### Usability

| ID | Requirement | Priority |
|---|---|---|
| UX-01 | First-run setup that tests hardware and picks settings | P0 |
| UX-02 | Global hotkeys | P0 |
| UX-03 | Profiles | P0 |
| UX-04 | Import OBS scene collections and profiles | P0 |
| UX-05 | Dockable layout, light and dark themes | P1 |
| UX-06 | Command palette and source search | P1 |
| UX-07 | Live performance panel showing cost per source and plugin | P1 |
| UX-08 | WebSocket remote control, compatible with obs-websocket | P0 |
| UX-09 | Lua and Python scripting | P1 |
| UX-10 | Stats panel: CPU, memory, skipped and lagged frames | P0 |
| UX-11 | Log files and log viewer | P0 |
| UX-12 | Update checker | P1 |
| UX-13 | Translations and portable mode | P2 |

### Low-end PC support

| ID | Requirement | Priority |
|---|---|---|
| LOW-01 | Detect available hardware encoders and pick the best one | P0 |
| LOW-02 | "Low-end" preset for 1080p 60 fps | P0 |
| LOW-03 | Choose or detect the right GPU on two-GPU laptops | P0 |
| LOW-04 | Warn about frame drops and suggest 1080p30 or 720p60 | P0 |
| LOW-05 | Reduced-rate or paused preview | P0 |
| LOW-06 | Built-in benchmark that runs the pass test | P1 |

## 6. OBS plugin support

- **Phase 1:** build plugin support into the first release (the P0 rows).
- **Phase 2:** test popular plugins, fix failures and publish the compatibility list.

Until Phase 2 testing is done, label plugin support as experimental.

| ID | Requirement | Priority |
|---|---|---|
| PLG-00 | Keep the first release plugin-ready: build on `libobs`, keep its module interface intact and keep a Qt Widgets main window | P0 |

**Requirement:** a plugin that works in OBS Studio should work in this app, with no rebuild or change by its author, on the same OS, CPU and matching OBS version. Any plugin that fails is treated as a bug.

| ID | Requirement | Priority |
|---|---|---|
| PLG-01 | Load source, filter, transition, encoder, output and service modules | P0 |
| PLG-02 | Implement the frontend API used by plugins that add docks, menus and events | P0 |
| PLG-03 | Support the OBS 33 plugin folder layout and the legacy locations | P0 |
| PLG-04 | Plugin manager: list, enable, disable, show load errors | P0 |
| PLG-05 | Safe mode that starts without third-party plugins | P0 |
| PLG-06 | Keep a public compatibility list of tested plugins | P1 |
| PLG-07 | Crash isolation for risky plugins (research item) | P2 |

| ID | Requirement | Priority |
|---|---|---|
| PLG-08 | Keep the `libobs` and frontend API binary-compatible with the matching OBS release | P0 |
| PLG-09 | Ship the same Qt major version as that OBS release, and a Qt version its plugins can load | P0 |
| PLG-10 | Provide a Qt Widgets main window so plugin docks, menus and dialogs attach as in OBS | P0 |
| PLG-11 | Include `obs-websocket` and `obs-browser`, which other plugins and tools can depend on | P0 |
| PLG-12 | Run OBS Lua and Python scripts | P1 |
| PLG-13 | Install plugins using the same folder layout and packages as OBS | P0 |
| PLG-14 | Follow new OBS releases and retest the plugin list for each | P1 |

**Phase 2 acceptance:** test the most used plugins by name on Windows and macOS, and publish pass or fail.

**Known risks, to state publicly:**

- A plugin built only for Windows cannot run on macOS.
- A plugin that depends on the internal layout of the OBS window may break with a new UI.
- Plugins may act only on the horizontal canvas until their authors add vertical support.
- Because of these, "all plugins" is the target and cannot be guaranteed in advance.

## 7. Performance

"Much faster" is a release requirement, measured against OBS 33.0 on the same machines and settings. The numbers are proposed; adjust them after the first benchmark. Rust alone will not deliver them: speed comes from lazy loading, a lighter UI and profiling. Encoding speed depends mostly on the encoder and hardware.

| Metric | Target against OBS |
|---|---|
| Cold start to usable preview | 40% faster |
| Idle memory | 30% lower |
| Idle CPU with preview open | 25% lower |
| Scene switch response | No worse |
| Dropped or lagged frames under load | No worse |
| Encoding speed | Same (set mostly by the encoder and hardware) |

## 8. Low-end PC

Reference machine: Intel Core i3 6th generation, 12 GB DDR3, GeForce 920M 2 GB. Encode with Intel Quick Sync.

| ID | Requirement | Priority |
|---|---|---|
| PERF-01 | One orientation at 1080p 60 fps: 60-minute stream with under 0.5% dropped or skipped frames | P0 (stretch until tested) |
| PERF-02 | Fall back to 1080p30, then 720p60 | P0 |
| PERF-03 | Both orientations on the reference machine: start at 720p30 each (1280x720 and 720x1280) and raise only if the test passes | P1 |

Two 1080p60 streams are not a requirement on this machine.

## 9. Licence

- Release under GPL v2 or later and publish source for every binary.
- Keep notices in reused code and check every dependency's licence.
- Use your own name, logo and artwork.

## 10. Acceptance for first release

1. All P0 requirements pass on Windows 10, Windows 11 and macOS 26.
2. A scene with two layouts survives restart, export and import.
3. Both orientations stream together for 60 minutes on a mid-range PC, with audio in sync.
4. PERF-01 result is measured and published, pass or fail.
5. At least one third-party plugin with its own dock loads and works on Windows and macOS. Wider testing is Phase 2.

## 11. Out of scope for now

Mobile apps and cloud services. Linux systems other than PLT-06.

## 12. Open decisions

- Intel Mac support (PLT-03).
- How much of the OBS C++ frontend behaviour to port first, since a Rust app cannot simply fork it.
- Which plugins to test first in Phase 2.

## 13. Source coverage checklist

Read from `obsproject/obs-studio` at commit `8057a2e` (18 December 2026, development branch, so it may include work not in 33.0), plus the `obs-browser` and `obs-websocket` submodules. Method: scanned component registrations, UI text, folders and selected files. It was not a line-by-line review, and nothing was built or run. Linux-only features are left out.

| Area | Found in the code | Where | Priority |
|---|---|---|---|
| Sources, all | Scene, group, colour, image, slideshow, media, browser, VLC playlist | `libobs`, `image-source`, `obs-ffmpeg`, `obs-browser`, `vlc-video` | P0 (VLC P2) |
| Sources, Windows | Display, window and game capture, video capture device, audio capture, ASIO, GDI+ text | `win-capture`, `win-dshow`, `win-wasapi`, `win-asio`, `obs-text` | P0 (ASIO P1) |
| Sources, macOS | Screen, display and window capture, app audio, camera, Core Audio, Syphon, FreeType text | `mac-capture`, `mac-avcapture`, `mac-syphon`, `text-freetype2` | P0 (Syphon P1) |
| Pro video hardware | AJA, DeckLink, DeckLink captions | `aja`, `decklink`, `decklink-captions` | P2 |
| Game capture options | Anti-cheat hook, overlays, frame rate limit, hook rate, foreground hotkey, game audio (beta) | `win-capture` | P0 |
| Video filters | Chroma, colour and luma key, colour correction, LUT, crop, mask, scale, scroll, sharpen, render delay, video delay, HDR tone map, SDR on HDR | `obs-filters` | P0/P1 |
| Audio filters | Noise suppression, gate, compressor, upward compressor, expander, limiter, gain, 3-band EQ, invert polarity | `obs-filters` | P0/P1 |
| NVIDIA effects | Audio effects, green screen, blur, background blur | `nv-filters` | P2 |
| Transitions | Cut, fade, fade to colour, luma wipe, slide, swipe, stinger | `obs-transitions` | P0/P1 |
| Video encoders | x264, OpenH264, NVENC and QSV (H.264, HEVC, AV1), VideoToolbox, SVT-AV1, AOM AV1 | `obs-x264`, `obs-nvenc`, `obs-qsv11`, `mac-videotoolbox`, `obs-ffmpeg` | P0 (AV1 P1) |
| Audio encoders | AAC, Opus, PCM, ALAC, FLAC, CoreAudio AAC, libfdk AAC | `obs-ffmpeg`, `coreaudio-encoder`, `obs-libfdk` | P0 (lossless P1) |
| Outputs | RTMP, FLV, MP4, MOV, FFmpeg, HLS, MPEG-TS, replay buffer, WHIP, virtual camera | `obs-outputs`, `obs-ffmpeg`, `obs-webrtc` | P0/P1 |
| Accounts and docks | YouTube, Twitch and Restream sign-in; YouTube chat and control docks; custom browser docks | `frontend/oauth`, `frontend/docks` | P1 |
| Import | Classic OBS, OBS Studio, Streamlabs, XSplit | `frontend/importers` | P0 OBS, P2 others |
| Tools | Auto scene switcher, automatic captions, output timer, Lua and Python scripts | `plugins/frontend-tools` | P2 (scripts P1) |
| Screens and views | Studio Mode, projectors, multiview, system tray, multiple canvases | `frontend/widgets` | P1/P2 (canvases P0) |
| Editing | Undo/redo, copy and paste transform, flip, rotate, centre, fit, lock preview, snapping, zoom | `frontend` | P0 |
| Recording controls | Pause, split file, chapter marker, screenshot (program or source), remux | `frontend` | P0/P1 |
| Help and recovery | Auto-configuration wizard, stats, log viewer, log upload, crash handling, safe mode, repair, missing files, updater | `frontend` | P0/P1 |
| Accessibility and look | Colour overrides, font size, density, languages | `frontend/settings` | P1 |
| Remote control | WebSocket server with about 150 request types | `obs-websocket` | P0 |
| Browser scripting | `window.obsstudio` API with permission levels | `obs-browser` | P0 |
| Plugin API | Frontend API of about 100 functions | `frontend/api` | P0 |

## References

- https://github.com/obsproject/obs-studio
- https://obsproject.com/blog/obs-studio-33-0-release-notes
- https://docs.obsproject.com/
- https://support.google.com/youtube/answer/2853702
- https://obsproject.com/kb/hardware-encoding
- https://obsproject.com/forum/threads/geforce-920m-which-is-kepler-architecture-is-not-showing-nvenc-on-windows.108189
