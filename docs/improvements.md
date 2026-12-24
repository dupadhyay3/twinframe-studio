# Improvements

The next things to build after the first version, in the order of the list from the owner. The requirement IDs are in [requirements.md](../requirements.md).

| # | Improvement | IDs | Status |
|---|---|---|---|
| 1 | One audio setup | AUD-10 | Done |
| 2 | Sign in to platforms | ACC-01 to ACC-04 | Built, waits for registered apps |
| 3 | Scheduled live streams | ACC-05 | Built, waits for registered apps |
| 4 | One form for all platforms | ACC-06, ACC-07 | Built, waits for registered apps |
| 5 | Installers to download | PLT-07 | Open |
| 6 | Systems | PLT-01, PLT-02, PLT-04, PLT-06 | Open |

## 1. One audio setup

The same sounds, set up once, whether the stream is horizontal, vertical or both.

- The first setup asks for the microphone and the sound of the computer. Later they are under **Audio**.
- A test records in all three modes and compares the sound.
- The app warns when a scene has the same microphone a second time, and offers to mute one.
- A camera that gets separate settings in the two layouts keeps its sound only once.

## 2. Sign in to platforms

Sign in in the browser, as in OBS and Camo Studio. Each platform shows its icon: Twitch, YouTube, Kick, Restream, Facebook and Instagram.

The owner does not want to register apps at the platforms yet. Until then the app hides signing in, and uses stream keys and the WHIP address. The steps for later are in [platforms.md](platforms.md).

Restream also takes WebRTC: paste its WHIP address. It needs no bearer token, and gets H.264 video and Opus sound.

## 3. Scheduled live streams

For YouTube and Restream. After signing in, the app lists the upcoming streams with title, picture and time. Pick one and go live to it.

- YouTube: `liveBroadcasts.list`, then bind the stream.
- Restream: `GET /v2/user/events/upcoming`, then use the stream key of that event.
- A button refreshes the list. A message says when nothing is scheduled.

## 4. One form for all platforms

Title, description, category, tags and picture in one place. Each platform only gets the fields that it knows.

| Platform | Fields |
|---|---|
| YouTube | Title, description, picture, who can watch, scheduled time |
| Twitch | Title, category, tags, language |
| Kick | Title, category, tags |
| Restream | A title for each channel, and a description where the channel has one |
| Facebook, Instagram | On their websites for now. Facebook from the app after approval by Meta |

- Twitch: the app shows the upcoming schedule. Picking an entry fills in its title and category.
- Kick has no list of scheduled streams, because it offers no public interface for it.

## 5. Installers to download

Real installers, not ZIP files.

## 6. Systems

macOS, Windows x64, Windows on ARM and Ubuntu.
