# User guide

![The main window: scenes and sources on the left, both layouts in the middle, the settings of a source on the right](window.png)

## Install

1. Download the file for your computer from the [releases page](https://github.com/dupadhyay3/twinframe-studio/releases): `windows-x64-setup.exe` for most Windows computers, `windows-arm64-setup.exe` for those with an ARM processor such as Snapdragon, `macos-arm64.dmg` or `ubuntu-26.04-amd64.deb`.
2. **Windows 10 or 11:** if Edge or Chrome say that the file is not commonly downloaded, choose to keep it. Start the installer. It is not signed, so Windows shows a warning: choose **More info**, then **Run anyway**. [Why Windows warns](signing.md).
3. **macOS 26 or later, Apple Silicon:** open the disk image and drag the app to Applications. At the first start macOS refuses: open **System Settings, Privacy & Security** and choose **Open Anyway**. Allow the screen recording, the camera and the microphone when macOS asks. Screen recording needs a restart of the app.
4. **Ubuntu 26.04 or later:** open a terminal in the folder with the package and enter `sudo apt install ./TwinFrame-Studio-*.deb`. Start the app from the list of apps. To show your screen, add **Screen or window**: the desktop asks what to share. The virtual camera also needs `sudo apt install v4l2loopback-dkms`.

## First stream

1. The first setup asks what you want to stream and tests your computer to find a quality that it can keep up. If you use OBS Studio, it can bring your scenes, channel and quality along.
2. Press **+** next to **Sources** to add your screen, game or camera, and **+** next to **Audio** to add your microphone, if you have not chosen it in the setup. You set up the sound once: horizontal, vertical and all scenes use it.
3. Open **Settings**, choose your platform and enter the stream key of your channel. **Open the website** shows where the key is. For Restream over WebRTC, choose **Restream WHIP** and paste the address. If your version can sign in to the platform, you can do that instead of entering a key. Accounts and keys are kept in the password store of your computer, never in a file.
4. Press **Go Live**. The bar at the top shows the time, the bitrate and lost frames. **Record** works with or without a stream.

## Title and schedule

Press **Title and schedule** at the top after signing in.

- **Title, description, category, tags and thumbnail** are in one form. Each platform gets only what it knows, when you go live or press **Send now**.
- **Game:** search for it under **Twitch category** or **Kick category**. YouTube lets apps set only a category, such as Gaming. For the game itself, pick a scheduled stream and press **Choose the game**, which opens YouTube Studio.
- **Scheduled streams** of YouTube and Restream are in a list. Click one, then press **Go Live**. This also sets up the channel to use your account. **Refresh** looks for new ones. On Twitch, picking one fills in the title and category.
- Facebook, Instagram and Restream channels without this keep the title that you set on their website.

This button is only there if your version can sign in to a platform. The builds cannot do this yet: [platforms.md](platforms.md) says what is missing.

## Horizontal and vertical

Each scene has two layouts. They share the sources and the sound, but each has its own places and sizes.

- Choose **Horizontal** or **Vertical** above the source list, or click a preview, to choose the layout that you change.
- A source with the chain sign is in both layouts. Changing its text or camera changes both; moving it changes only one.
- To stream both on one YouTube channel, choose **Both** in its row under **Where to stream** in **Settings**. This needs your YouTube account, starts two streams there with the same title and thumbnail, and needs twice the upload speed. In **Streams and recordings** you can stop each on its own.
- To send both to Restream, choose **Both** in its row. This works with your account and with a stream key, but not with Restream WHIP. The app cannot choose which channel gets which layout: before you go live, open each channel on the website of Restream and set its stream orientation to landscape, portrait or both.
- An empty vertical layout can be made from the horizontal one with one click.
- **Settings, Stream** decides which layouts run. Each channel gets one of the two.
- **Streams and recordings** starts and stops each one by itself.
- When a stream is ended on the website of YouTube or Restream, the app stops sending it and says so, normally within a minute. This needs you to be signed in. Twitch and Kick only say whether you are live, so the app tells you when they show you as offline and you decide.
- When the connection is lost, the app tries to connect again for up to 5 minutes. Then it ends the stream and tells you.

Two layouts are more work than one. On a computer with a weak graphics card, start with 720p and 30 frames per second.

## Useful to know

| To do this | Do this |
|---|---|
| Find anything by name | Ctrl+K, on a Mac Cmd+K |
| Keep a source at its place | Close the lock beside its name |
| Place without snapping | Hold Ctrl while you drag |
| Look closer at a preview | Ctrl and the wheel, or **View, Zoom In**. Ctrl+0 shows the whole picture again |
| Protect the previews from accidental changes | **View, Lock the Previews** |
| See what you can do with a source or scene | Right-click it |
| Use a source in another scene or layout | Right-click, **Copy**, then **Paste** there. A separate copy has its own settings |
| Prepare a scene while viewers see another | **Studio Mode**: what you edit is on the left, what viewers see is on the right. **Put on air** shows it to them |
| Show chat beside the scenes | **Docks, Chat and Web Pages** |
| Save the last minutes | Set **Replay length** in **Settings, Recording**, then **Start replay** |
| Keep the sound of recordings without any loss | **Settings, Recording, Record the sound without loss** |
| Appear in video calls (Windows) | Start the camera under **Streams and recordings** and choose "OBS Virtual Camera" in the other program |
| Use a Stream Deck or phone app made for OBS | **Tools, WebSocket Server Settings** |
| Run Lua or Python scripts | **Tools, Scripts** |
| Set keyboard shortcuts | **Settings, App, Keyboard shortcuts** |
| Move your scenes to another computer | **Settings, Scenes and profile, Export scenes** |

Plugins for OBS Studio are explained in [plugins.md](plugins.md).

## If something is wrong

- **Lost frames:** the bar at the bottom shows whether drawing or encoding is too slow. Click it to see which source takes the most time. Lower the frames per second first, or turn on **Weak computer** in **Settings, Quality**.
- **The screen capture is black:** on a laptop with two graphics cards, choose the other one in **Settings, Quality**. On a Mac, check the permission for screen recording.
- **"(missing file)" beside a source:** its picture or video was moved. Select the source and choose the file again.
- **The app closes at the start:** start it again. A plugin that caused this is turned off and named. **Settings, App, Plugins** can also start the app without any.
- **Scenes look wrong after a power cut:** the app keeps a copy from its last start and uses it if a file is damaged.
- **Anything else:** **Settings, App, Show the log** has a button for the folder with the logs. Stream keys are not in them. Add the newest log when you [report a problem](https://github.com/dupadhyay3/twinframe-studio/issues).
