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
