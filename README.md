# TwinFrame Studio

> **Made by a streamer, for streamers.**

An open-source streaming and recording app for Windows and macOS. One scene, two layouts: stream horizontal, vertical or both at once.

**Status: early development.** The app runs on Linux for development. It has not been built or tested on Windows or macOS yet, so there is no download. The features below are goals; [CHANGELOG.md](CHANGELOG.md) lists what exists.

## Goals

- **Horizontal and vertical streaming:** each scene has its own editable layout for each orientation, with one shared audio mix.
- **OBS-style studio:** scenes, sources, filters, transitions, recording, replay buffer and streaming.
- **OBS plugin support:** experimental until popular plugins are tested.
- **Fast and light:** built in Rust, aiming to be much faster than OBS Studio.
- **Low-end friendly:** targets 1080p 60 fps in one orientation on modest PCs with a hardware encoder.
- **Clean, responsive interface:** simple by default, advanced when you need it.

## Platforms

| OS | Version |
|---|---|
| Windows | 10 (22H2) and 11, x64 |
| macOS | 26 and later, Apple Silicon |

## Built with

Rust, [`libobs`](https://github.com/obsproject/obs-studio) and Qt Quick (QML).

## Documentation

| File | Contents |
|---|---|
| [requirements.md](requirements.md) | What the app must do |
| [plan.md](plan.md) | Phases and milestones |
| [product-features.md](product-features.md) | Feature reference |
| [AGENTS.md](AGENTS.md) | How to develop, build, test and commit |
| [CHANGELOG.md](CHANGELOG.md) | What has changed |

## Roadmap

1. **Phase 1:** first release, including built-in plugin support.
2. **Phase 2:** plugin testing and more features.
3. **Phase 3:** remaining features.

## Contributing

Contributions are welcome. Read [AGENTS.md](AGENTS.md) first: each change needs lint, build, tests, a run check and a changelog entry. These rules apply to people and AI agents.

## License

GPL v2 or later. See [LICENSE](LICENSE).

TwinFrame Studio is an independent project. It is not affiliated with or endorsed by the OBS Project.
