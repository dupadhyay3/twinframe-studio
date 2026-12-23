# Product Features: TwinFrame Studio

> **Made by a streamer, for streamers.**

Working reference, 23 December 2026. Baseline: OBS Studio 33.0.

This is an early background document. Where it differs from `requirements.md`, follow `requirements.md`.

## 1. Product goal

A desktop app for live streaming and recording with OBS Studio's core features, noticeably lighter and quicker to use, that runs existing OBS plugins.

- **Feature parity:** the aim is every OBS feature. P0 to P2 set the order, and the list below is a summary, so audit it against OBS before claiming parity.
- **Low-end goal:** stream at 1080p 60 fps on modest PCs with a hardware video encoder.

**Priorities:** P0 = first release, P1 = next, P2 = later.

## 2. Key decision: build on libobs

`libobs` is OBS Studio's core library. Native OBS plugins are compiled against it.

| Approach | OBS plugin support | Effort | Speed potential |
|---|---|---|---|
| **A. libobs + new or reworked Qt UI (recommended)** | Best | Medium | Startup, memory, UI |
| B. libobs + web UI (Tauri or Electron) | Source, filter, encoder and output plugins can work. Plugins that add Qt docks or menus need a Qt bridge | High | Depends on UI; Electron adds memory |
| C. New engine from scratch (Rust/C++) | Would require re-creating the libobs and frontend APIs | Very high | Most freedom, unproven |

**Licence:** this project is open source. Release it under GPL v2 or later, matching OBS Studio, so you can build on `libobs` and reuse OBS code.

- Keep existing copyright and licence notices in reused code, and mark your changes.
- Publish the source for every binary release.
- Check the licence of each bundled dependency, especially encoders.
- Use your own name, logo and artwork.

## 3. Features

### 3.1 Scenes and sources

| Feature | Priority |
|---|---|
| Unlimited scenes and scene collections | P0 |
| Display, window and game capture | P0 |
| Webcam and capture card input | P0 |
| Image, text, colour and media file sources | P0 |
| Browser source (CEF) | P0 |
| Groups, nested scenes, transform, crop, snapping | P0 |
| Undo and redo | P0 |
| Image slideshow | P1 |
| Application audio capture source | P0 |
| VLC playlist source | P2 |
| Blackmagic DeckLink input and output | P2 |
| Show and hide transitions per source | P1 |
| Multiple canvases (for example 16:9 and 9:16) | P0 |

### 3.2 Video

| Feature | Priority |
|---|---|
| GPU compositing: Direct3D 11 (Windows); OpenGL and Metal (macOS) | P0 |
| Filters: chroma key, colour correction, crop, mask, scaling | P0 |
| Transitions: cut, fade, swipe, stinger | P0 |
| Studio Mode (preview and program) | P1 |
| HDR workflows | P1 |
| Virtual camera | P1 |
| Multiview and projectors | P2 |
| Filters: LUT, sharpen, scroll, render delay | P1 |
| Transitions: slide, fade to colour, luma wipe | P1 |
| Per-scene transition override | P1 |

Note: the Metal renderer arrived in OBS 32.0 as experimental. Test it before making it the default.

### 3.3 Audio

| Feature | Priority |
|---|---|
| Mixer with per-source volume, mute, meters | P0 |
| Desktop, app and microphone capture | P0 |
| Filters: noise suppression, gate, compressor, limiter, gain | P0 |
| Monitoring and sync offset | P0 |
| Multiple recording tracks | P0 |
| VST 2.x and VST3 plugin filters | P1 |
| Filters: expander, upward compressor, 3-band EQ, invert polarity | P1 |
| Push-to-talk and push-to-mute | P0 |
| Audio ducking (sidechain) | P1 |

### 3.4 Recording and streaming

| Feature | Priority |
|---|---|
| Hardware encoding: NVENC, AMD AMF, Intel QSV, Apple VideoToolbox | P0 |
| Software encoding (x264) | P0 |
| Hybrid MP4/MOV recording | P0 |
| RTMP/RTMPS to YouTube, Twitch, Facebook, custom servers | P0 |
| Replay buffer | P0 |
| Auto reconnect and dynamic bitrate | P0 |
| SRT and WHIP (WebRTC) | P1 |
| Stream to several services at once (new; not built into the OBS code reviewed) | P0 |
| Automatic remux to MP4 and recording file splitting | P1 |
| Chapter markers in recordings | P2 |
| Multitrack video streaming | P2 |
| Stream delay | P1 |

### 3.5 Usability

| Feature | Priority |
|---|---|
| First-run setup that tests hardware and picks settings | P0 |
| Global hotkeys | P0 |
| Profiles | P0 |
| Import OBS scene collections and profiles | P0 |
| Dockable layout, light and dark themes | P1 |
| Command palette and source search | P1 |
| Live performance panel showing cost per source and plugin | P1 |
| WebSocket remote control, compatible with obs-websocket | P0 |
| Lua and Python scripting | P1 |
| Stats panel: CPU, memory, skipped and lagged frames | P0 |
| Log files and log viewer | P0 |
| Update checker | P1 |
| Translations and portable mode | P2 |

### 3.6 Low-end PC support

| Feature | Priority |
|---|---|
| Detect available hardware encoders and pick the best one | P0 |
| "Low-end" preset for 1080p 60 fps | P0 |
| Choose or detect the right GPU on two-GPU laptops | P0 |
| Warn about frame drops and suggest 1080p30 or 720p60 | P0 |
| Reduced-rate or paused preview | P0 |
| Built-in benchmark that runs the pass test | P1 |

## 4. OBS plugin support

| Requirement | Priority |
|---|---|
| Load source, filter, transition, encoder, output and service modules | P0 |
| Implement the frontend API used by plugins that add docks, menus and events | P0 |
| Support the OBS 33 plugin folder layout and the legacy locations | P0 |
| Plugin manager: list, enable, disable, show load errors | P0 |
| Safe mode that starts without third-party plugins | P0 |
| Keep a public compatibility list of tested plugins | P1 |
| Crash isolation for risky plugins (research item) | P2 |

Limits to state publicly:

- A Windows plugin binary does not run on macOS. Each plugin needs a build for that OS and CPU.
- Compatibility is per OBS version. Publish which libobs version each release matches.
- "All plugins work" should not be promised. Test the popular ones by name.
- OBS says legacy third-party plugin locations load until OBS 34.0. Plan for that change.

## 5. Performance targets

These are proposed targets, not measurements. Benchmark OBS 33.0 on the same machines first, then adjust.

| Metric | Target against OBS |
|---|---|
| Cold start to usable preview | 40% faster |
| Idle memory | 30% lower |
| Idle CPU with preview open | 25% lower |
| Scene switch response | No worse |
| Dropped or lagged frames under load | No worse |
| Encoding speed | Same (set mostly by the encoder and hardware) |

How to get there:

- Load plugins and browser sources only when needed.
- Start the UI first and initialise devices in the background.
- Pause or lower the frame rate of the preview when it is hidden.
- Keep video frames on the GPU and avoid copies to system memory.
- Profile before rewriting anything.

"Much faster" overall is unlikely on the same engine. Aim the claim at startup, memory and responsiveness.

## 6. Low-end PC target: 1080p 60 fps streaming

These are proposed targets to test on real hardware.

| Item | Minimum spec |
|---|---|
| CPU | 2-core, 4-thread; Intel 6th generation Core i3 or better |
| Graphics | Integrated or entry-level GPU with a working H.264 hardware encoder |
| Memory | 8 GB |
| Mac | Any Apple Silicon Mac |
| Network | Stable upload above the stream bitrate, with headroom |

**Reference machine (weakest test PC):** Intel Core i3 6th generation, 12 GB DDR3, NVIDIA GeForce 920M 2 GB.

- The 920M is reported to have no NVENC encoder, so encode with Intel Quick Sync on the integrated graphics.
- Run compositing on the Intel GPU too, to avoid copying frames between GPUs.
- 1080p60 is a stretch goal on this machine until the pass test succeeds.

**"Low-end" preset**

- 1080p at 60 fps, H.264, hardware encoder (Quick Sync, NVENC, AMF or VideoToolbox).
- 6 Mbps to start. YouTube lists 6 Mbps minimum and 17 Mbps recommended for 1080p60, so use 9 to 12 Mbps or more there if the upload allows.
- Keyframe interval of 2 seconds.
- Encode once and reuse it for recording.
- Each frame has about 16.7 ms, so keep capture, compositing and encoding on the GPU.
- Preview at reduced frame rate; heavy filters and browser sources off by default.

**Baseline with OBS on the reference machine (do this first):**

- Encoder QuickSync H.264, 1080p 60 fps, CBR 6000 Kbps, keyframe interval 2 s.
- Run OBS on the Intel GPU (Windows Settings > Display > Graphics).
- Record 10 minutes, then note CPU use, skipped frames and lagged frames from View > Stats.

**Pass test:** a 60-minute stream of a typical scene (capture, webcam, microphone, one overlay) with under 0.5% dropped or skipped frames.

**Limits:** PCs without a usable hardware encoder must use x264, and 1080p60 is not guaranteed there; offer 720p30. If frames drop, fall back to 1080p30, then 720p60. A demanding game on the same PC may force this.

## 7. Platforms

- Windows x64 (ARM64 later).
- macOS on Apple Silicon (decide on Intel support early).
- macOS needs screen recording, camera and microphone permissions, code signing and notarisation.
- Windows game capture needs signing and testing against anti-cheat software.

## 8. Roadmap

1. **Proof of concept:** build libobs on both platforms, show a preview, record one screen, load three popular plugins, and run the low-end pass test.
2. **MVP:** all P0 items.
3. **Beta:** P1 items, compatibility list, benchmarks published.
4. **Later:** P2 items.

## 9. Open questions

- Who is the first user: gamers, educators, or businesses?
- Which plugins must work on day one?

## Appendix: features found in the OBS source code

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
