# AGENTS.md

> **Made by a streamer, for streamers.**

Instructions for any AI coding agent or assistant working on this project.

## Project

**TwinFrame Studio** is an open-source (GPL v2 or later) streaming and recording app for Windows 10+ and macOS 26+. Built in Rust on `libobs`, with a Qt Quick (QML) interface. It aims to be much faster than OBS Studio, support OBS plugins, and stream horizontal and vertical layouts from one scene.

## Read first

1. `requirements.md`: what to build. Requirement IDs such as `ORI-02` are the reference.
2. `plan.md`: the order of work and each milestone's exit test.
3. `decisions.md`: technical choices and their reasons. Add yours.
4. `product-features.md`: background and the features found in the OBS source.

If they disagree, `requirements.md` wins. Report the conflict.

## Current state

The app runs on Linux: main window, both layouts, recording and streaming. GitHub Actions builds, installs and starts it on Windows, macOS and Ubuntu, and checks the window and a recording of both layouts, but those computers have no graphics card, and no person has tried it there. So no milestone in `plan.md` is complete: their exit tests need real computers. The phase table in `plan.md` shows the order of work. Update this section when a phase or milestone is completed.

## Code layout (planned)

| Folder | Contents |
|---|---|
| `crates/obs-sys` | Generated `libobs` bindings |
| `crates/obs` | Safe Rust wrapper |
| `crates/core` | Scene model, layouts, settings and saving; no `libobs` |
| `crates/engine` | Applies the scene model to `libobs`: canvases, sources, outputs |
| `crates/platforms` | Accounts at Twitch, YouTube, Kick and Restream; no Qt and no `libobs` |
| `crates/frontend-api` | OBS frontend API for plugins |
| `crates/app` | Application and UI logic |
| `ui/` | QML screens and components |
| `bridge/` | Minimal C++ for Qt |
| `vendor/obs-studio` | OBS source, pinned to a release tag; do not edit without approval. Not in Git: run `scripts/fetch-obs.sh` |

## Development instructions

- Before starting, check that the needed tools are installed: stable Rust, a C++ compiler (Visual Studio on Windows, Xcode on macOS), CMake, Qt 6 and Git. If one is missing, say so and ask before installing.
- Use the Qt version that matches the pinned OBS release.
- Pick one task from the current milestone in `plan.md`. Say what you will change before you change it.
- Write tests along with the code.
- Make every feature work on Windows, macOS and Ubuntu, or state which one is missing.

## Build instructions

- Build `libobs` and the OBS modules first, then the app.
- Follow the build setup of the pinned OBS release. Do not invent build options.
- Fix errors and new warnings before moving on. Do not hide them.
- When a build step works, record it in this file so the next agent can repeat it.

Working steps, from the repository root (Git Bash on Windows):

1. `scripts/fetch-obs.sh`: fetches OBS Studio 33.0.3 into `vendor/obs-studio` and checks the commit. It is not a submodule because this repository uses SHA-256 objects and OBS uses SHA-1.
2. `scripts/build-obs.sh`: builds `libobs` and the modules into `build/obs`, without the OBS window. `obs-browser` downloads Chromium; on Linux, `WITHOUT_BROWSER=1` leaves it out. Scripts need Python 3.8 to 3.10 on Windows (to 3.11 on macOS) with its headers; if CMake does not find it, set `Python_ROOT_DIR`.
3. `cargo clippy --all-targets -- -D warnings` and `cargo test`. Add `--workspace` to include the app, after step 4. The bindings need `libclang` (LLVM on Windows). On Windows, add `build/obs/rundir/RelWithDebInfo/bin/64bit` to `PATH` before testing. The engine test needs the FFmpeg command line tools and runs on Linux only. On Linux without a display, use `xvfb-run -a -s -noreset cargo test`: without `-noreset`, some tests fail at random.
4. `scripts/build-app.sh`: builds the Qt bridge and the app, and prints the command that runs them. Set `QT_DIR` to Qt 6.11.1 with Qt Quick, installed with the Qt installer. The Qt that OBS downloads is the same version but has no Qt Quick (`qtdeclarative`).
5. `scripts/package.sh`: makes the installer on Windows (needs NSIS), the disk image on macOS, and the `.deb` on Ubuntu (needs `patchelf`), in `build/package`. GitHub Actions does all these steps when code lands on `main`, or when you start **Build** by hand, and keeps the packages of the newest build. A push to another branch builds nothing. A push to `main` whose `CHANGELOG.md` has a change for users under `[Unreleased]` (not only "Development:") becomes a release once all builds are green: GitHub Actions raises the last number of the version, dates the changelog, puts that commit and its tag on `main`, and publishes the four installers with the text of `scripts/release-notes.sh` (`packaging/release-notes.md` and the changelog of that version). For another version, such as 0.2.0, start **Build** by hand on `main` with **release** and **version**. Do not change the version or push tags yourself. `scripts/test-release.sh` tests this without GitHub. If GitHub had no free computer for a build, run the failed jobs of that run again.
6. `scripts/test-ui.sh` clicks every button of the interface on Ubuntu, and checks that the app understands each command and the tests of the app pass (needs `qt6-declarative-dev-tools` and `qml6-module-qttest`).
7. `clang-format -i` for `bridge/`, `qmlformat -i` and `qmllint` for `ui/`.

The tools are those of the pinned OBS release: Visual Studio 2026 on Windows, Xcode 26.5 on macOS. Ubuntu 26.04 needs the packages listed in `.github/workflows/build.yml`, and uses its own Qt, so leave `QT_DIR` out there.

## Run instructions

- `packaging/publisher.txt` is the name that all packages show as the publisher. `scripts/sign-windows.sh` signs the Windows files if the secrets of `docs/signing.md` are set.
- `twinframe-studio --plugin FILE [--plugin-data DIR]` loads one OBS plugin. Add `--smoke-test 5000` to add a scene, close by itself and fail if the plugin added no dock, `--safe-mode` to load no installed plugins, and `--settings-folder DIR` to leave your own settings alone. `bridge/tests/test-dock` is a plugin for this.
- `scripts/test-app.sh APP [PLUGIN]` starts the built app, records both layouts and checks that the window is drawn, that a Lua script runs, the picture and the scene switch in the files, and that the app notices a crash. It needs FFmpeg, or `FFMPEG` set to its path. GitHub Actions runs it on Windows, macOS and a clean Ubuntu.
- `scripts/stress-app.sh APP` sends 700 random commands to the built app, and fails if it crashes, hangs or has an error in the interface. Run `scripts/test-ui.sh` first, and repeat it a few times after a large change. Ubuntu only.
- Accounts without the real platforms: `cargo run -p twinframe-platforms --example stand-in` serves a copy of them, and `twinframe-studio --platform-server http://127.0.0.1:47900` uses it. Set the `TWINFRAME_..._CLIENT_ID` variables of `docs/platforms.md` to any text when building. Never test with a real account.
- `ui/Backend.qml`, `crates/app/src/command.rs` and `crates/app/src/state.rs` describe the same messages between QML and Rust. Change them together.
- Qt draws the interface in software (decision 35). With Direct3D the window stayed blank, and with OpenGL Qt crashes, because `libobs` changes its context.
- Run the app after every change that affects behaviour, and check the log for errors.
- Make sure the app can find the `libobs` libraries, modules and data files.
- On macOS, check the screen recording, camera and microphone permissions.
- Use a release build to measure performance.

## Test instructions

- Run all tests before calling a task done (see "After every task").
- Unit-test the scene model, layout groups and settings without needing a GPU.
- Integration-test `libobs` by creating sources and recording a short clip.
- Check by hand: preview shows, horizontal and vertical both record, one scene switch changes both, audio stays in sync, and a plugin dock loads.
- Test performance on the weakest PC: a 60-minute stream with under 0.5% dropped or skipped frames.
- Use a test stream key or a local server, never a real channel key.
- If you cannot run a test, say which one and why.

## After every task (required)

Do these in order. A task is not complete until it is committed.

1. **Clean the code:** remove debug output, unused code and commented-out code.
2. **Format and lint:** run the formatter and linter for every language changed (Rust, C++, QML).
3. **Fix all lint issues.** Do not silence a rule just to pass; if an exception is needed, explain why in a comment.
4. **Build** the project.
5. **Test:** run all tests.
6. **Run** the app, check the changed feature and check the log for errors.
7. **Update `CHANGELOG.md`** (see below).
8. **Commit** the code and its changelog entry together, only when steps 1 to 6 pass.

If a step fails, fix it and start again from step 2. If you cannot complete a step, do not commit: report which step failed and why.

**Changelog rules** (Keep a Changelog 1.1.0, Semantic Versioning):

- Every commit adds or updates an entry under `[Unreleased]`, in that same commit.
- Use these headings: `Added`, `Changed`, `Deprecated`, `Removed`, `Fixed`, `Security`.
- Write for users: what changed for them, in one line, with requirement IDs. Do not paste commit messages.
- For work users cannot see (tests, refactoring, build), add a short line under `Changed`.
- GitHub Actions moves `[Unreleased]` to the new version at each release. When you merge `main` into your branch, check that your entries are still under `[Unreleased]`.

**Commit rules:**

- One task per commit.
- Use Conventional Commits (`feat`, `fix`, `docs`, `refactor`, `test`, `build`, `chore`): say what changed and why, with the requirement IDs, for example `feat(layouts): add vertical group to scenes (ORI-02)`.
- Never commit secrets, stream keys or build output.
- Do not push, rewrite history or merge without permission.

## How to work

- Take one task at a time and name the requirement IDs it covers.
- Read the existing code before changing it. Keep changes small and focused.
- Check `libobs` behaviour in `vendor/obs-studio`. Do not guess function names or signatures.
- Ask before adding a dependency, changing the architecture or changing a requirement.
- State what you could not build, run or test. Never report an untested result as passing.

## Code rules

- New application code is Rust. Use C++ only in `bridge/`.
- `unsafe` is allowed only in `obs-sys`, `obs` and FFI boundary code, with a `SAFETY:` comment.
- Never let a Rust panic cross into C or C++.
- Release every `libobs` reference you take; prefer RAII wrappers.
- Never block the UI, video or audio threads.
- Avoid copying video frames from GPU to system memory.

## Compatibility rules

- Do not break the `libobs` module interface or the OBS frontend API.
- Keep a Qt Widgets main window for plugin docks and menus.
- A change to one layout group must not change the other.
- Audio is one mix per scene, shared by both outputs.

## UI rules

- Clean, consistent design using shared colour, type and spacing values.
- Must work from 1280x720 to 4K, at 100% to 200% scaling.
- Go Live, Record and live status are always visible.
- Support keyboard use and plain-language labels.

## Performance

Measure before and after any change to capture, rendering, encoding or startup. Compare with OBS on the same machine. Weakest test PC: Intel i3 6th generation, 12 GB RAM, GeForce 920M (encode with Intel Quick Sync).

## Security and licence

- Never log or commit stream keys or account tokens. Store them in the OS credential store.
- Keep copyright notices on reused code and check the licence of new dependencies.
- Do not use the OBS name or logo as this app's branding.

## Definition of done

- The requirement is met and tested.
- Lint, build, tests and a run check pass on Windows, macOS and Ubuntu, or the gap is stated.
- `CHANGELOG.md` is updated and the work is committed.
- Documents are updated if behaviour or commands changed.
