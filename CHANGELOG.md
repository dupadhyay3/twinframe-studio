# Changelog

All notable changes to this project are documented in this file.

The format follows [Keep a Changelog 1.1.0](https://keepachangelog.com/en/1.1.0/), and the project uses [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [0.1.1] - 2027-01-02

### Added

- The first setup adds your screen, game and camera with a live preview, puts the camera in a corner, shows which step you are at, and starts your channel with one click on its service (UI-02, UX-01).
- Each preview says whether it goes live, is live, or is not streamed (UI-05, ORI-01).
- While you are live, the bar at the bottom shows each stream with its speed and lost frames. Click it to start or stop one (UI-05, ORI-11).
- A YouTube channel can stream both layouts at once: choose "Both" in its row in Settings. Both streams get the title, thumbnail and category, each can have its own scheduled stream, and a problem with one does not stop the other (ORI-10, ORI-11, ACC-01).
- A Restream channel can stream both layouts at once, with your account or one stream key: choose "Both" in its row in Settings. Set on the website of Restream which of your channels gets which layout (ORI-10, ORI-11).
- Choose the YouTube category of a stream, such as Gaming, from the list of YouTube. Apps cannot set the game there, so a button opens the picked stream in YouTube Studio for that (ACC-06).
- Terms of Service and Privacy Policy pages on the project website.
- Project website sitemap and canonical homepage link.

### Changed

- Each improvement comes out as its own version, with the installers for Windows, macOS and Ubuntu and the list of changes on its page (PLT-07).
- The app and its installers name spyD3R and Sohal007 as the publisher, also in the list of installed apps on Windows. Windows still warns, because this is not a signature (PLT-05).
- The guide says why Windows and browsers warn about the installer, and what to choose (PLT-05).
- The page of each release on GitHub lists what changed in that version, and has the installers for Windows, macOS and Ubuntu to download (PLT-07).
- Settings has sections at the side: Stream, Quality, Recording, Scenes and profile, Look, and App. The search still looks through all of them (UI-04, UI-07).
- Studio Mode shows the edited scene beside the one on air, for the layout that you choose. "Edited" and "On air" still show both layouts (VID-04, EDT-09).
- Drag scenes and sources to put them in another order (EDT-11, SRC-01).
- "Add a source" shows an icon and a short explanation for each kind. When you stream both layouts, it adds the source to both unless you untick it (SRC-02, ORI-04, UI-04).
- Questions such as "End the stream?" are a bar below the previews, so you still see your stream, and an open page keeps what you typed (UI-05, UI-06).
- Keyboard shortcuts warns when two actions have the same keys (UX-02).
- Title and schedule starts with the title. The scheduled streams are below it, and you choose the day and time of a new one from lists (ACC-05, ACC-06).
- A selected source shows its own settings and filters first. Its place, size, crop and group are under "Place" beside them (UI-04, SRC-04).
- Clearer words and units: "Rotate", "Crop" and "transition", with ms and ° in their fields, and "Late frames" and "Skipped frames" in the bar at the bottom (UI-07).
- Go Live and Record stand together at the right end, and Record has a red circle. Lost frames are a percentage that turns yellow or red, and the app names the stream that is reconnecting while the others go on (UI-05, UI-11).
- The name of a preview is right above its picture, and the previews no longer touch each other (UI-06).
- Go Live and Record wait until the first setup is done or skipped (UI-02).
- The title form says "Thumbnail" instead of "Picture" (ACC-06).
- Development: a leftover file of a test is gone.
- Development: `docs/progress.md` says which findings of the interface review are done and which are left.
- Development: GitHub Actions builds only when code lands on `main` or when someone starts it, and keeps only the newest packages.
- Development: the build can sign the Windows files as soon as there is a certificate (PLT-05).

### Fixed

- The search (Ctrl+K) always takes what you type. After a click in the preview, the text got lost and Enter could start a recording (UX-06).
- Settings asks before it drops changes or a stream key that you typed, whichever way you leave it (UI-04).
- The sound levels stay visible in small windows and with large text. They could vanish (AUD-01, UI-07, UI-15).
- Empty checkboxes, fields and choices have a border that you can see, small red and purple text is easier to read, and buttons in the light theme no longer turn white under the mouse (UI-07, UI-09).
- The app no longer crashes now and then when you close it while a stream is still trying to connect (OUT-06).
- The app notices when a stream is ended on YouTube or Restream while you are signed in, stops sending it and shows "Not live" with the reason. Before, "End stream" stayed. For Twitch and Kick it warns you when they show you as offline (OUT-06, ACC-01).
- When the connection is lost, the app says so, tries to connect again for 5 minutes and then ends the stream. Before, it could try for more than an hour (OUT-06).
- Go Live works after you sign in, also when Settings was closed without Save. Before, the channel still asked for a stream key (ACC-01).
- Streams with a YouTube account no longer stay hidden there: the app checks that YouTube shows the stream, starts it if YouTube does not, and tells you when it is live there or what is wrong (ACC-01, ORI-10).
- An older stream that never started no longer goes live on YouTube together with the new one (ACC-01).
- The app says what to do when live streaming is not turned on for your YouTube channel, or when Google did not get your permission (ACC-01, UI-04).
- A scheduled stream on YouTube or Restream can always be picked when you are signed in. Before, nothing happened if the channel was missing or still used a stream key, for example because Settings was closed without Save. Signing in now counts at once (ACC-01, ACC-05).

## [0.1.0] - 2026-12-25

The first version. It is an early one: few people have used it on their own computers.

### Added

- "Fit in the picture" for sources and groups. "Fill the picture" now covers all of it and cuts off the rest, instead of leaving bars (EDT-01, EDT-07).
- "Title and schedule" in the search for commands (ACC-06).
- Project planning documents: product features, requirements, development plan and agent instructions.
- Project slogan: "Made by a streamer, for streamers."
- Project name: TwinFrame Studio.
- README with project overview, planned features and documentation links.
- `LICENSE` file with the GPL version 2 text.
- Main window with scenes, sources, horizontal and vertical previews, an audio mixer, Go Live, Record and live status. Checked on Linux only so far (UI-01, UI-05, UI-06, UI-09 to UI-12).
- Edit each layout on its own: add, link, lock, hide and reorder sources, move and resize them with the mouse, and undo any change (ORI-02 to ORI-05, EDT-01 to EDT-04, EDT-10, EDT-11, SRC-07).
- Make a vertical layout from the horizontal one with one click (ORI-06, EDT-08).
- Settings for channels, quality, frame rate, recording folder and replay, plus scene collections and profiles. Stream keys stay in the system's password store (ORI-01, ORI-09, OUT-04, OUT-05, OUT-08, SRC-01, UX-03).
- Import a scene collection from OBS Studio into the horizontal layout, with a list of anything that could not come along (ORI-14, UX-04).
- Filters for pictures and sound, such as chroma key, colour correction and noise suppression (AUD-03, VID-02).
- Choose how scenes change, for example with a fade, and how long it takes. Both layouts change together (ORI-07, VID-03).
- Listen to a source yourself, and delay its sound to match the picture (AUD-04).
- A short setup when the app first starts (UI-02).
- Processor, memory and late frames in the status bar (UX-10).
- Docks from OBS plugins, beside the main screen. Plugins can switch scenes, start or stop outputs, and update their docks from background work (PLG-00, PLG-02, PLG-10).
- Keyboard shortcuts that also work while a game is in front: go live, end the stream, record, save the replay, show a scene, and mute, hold to talk or hold to mute for each sound (UX-02, AUD-08).
- Log files of the last 10 starts, and a page in the settings that shows the newest one (UX-11).
- A test of your computer in the first setup, which finds the best encoder and quality it can stream (UX-01, LOW-01, LOW-02).
- A warning with lighter settings to choose when your computer or connection cannot keep up (LOW-04, PERF-02).
- A setting for weak computers, and a button that pauses the previews (LOW-02, LOW-05).
- Plugins that are installed for OBS Studio load by themselves, from the new and the older plugin folders. A page in the settings lists them, turns them on and off and shows why one does not run (PLG-03, PLG-04, PLG-13).
- A plugin that makes the app close at the start is turned off the next time, and the app can start without any plugins (PLG-05).
- A page that starts and stops each stream and recording on its own (ORI-10, ORI-12).
- A choice of graphics card in the advanced settings, for laptops with two (LOW-03).
- A message with the reason and the log folder when the app cannot start (UX-11, UI-04).
- A search field in the settings, which also finds advanced settings and common other names (UI-04).
- Up to six audio tracks in recordings: choose the tracks of each sound in its settings (AUD-05).
- Web pages as sources, such as alerts and chat boxes, with the browser module of OBS Studio. Not tested on a computer with a screen yet (SRC-05, PLG-11).
- Flip a source, move it to the middle, and copy its place, size, crop and turn to another source, also between layouts (EDT-01, EDT-07, SRC-06).
- Put sources in a group to move, resize, hide, lock and reorder them together, separately in each layout. Imports from OBS keep their groups (SRC-06, EDT-05, UX-04).
- Show a scene inside another scene, each layout with its own version of it. Imports from OBS keep these too (SRC-06, UX-04).
- Import a profile from OBS Studio: channel, quality, encoder, recording folder and replay. The stream key goes to the system's password store (UX-04, OUT-04).
- Remote control with tools for OBS, such as Stream Deck and phone apps: turn it on under Tools, WebSocket Server Settings. They can switch scenes, start and stop the outputs, show, hide, move and change sources, and change the sound. The app saves these changes and can undo them (UX-08, PLG-11).
- Pause and resume recordings, continue in a new file at any time or after a set number of minutes, and mark chapters. Each has a keyboard shortcut. To pause while live, turn on "Encode recordings separately" (OUT-03, OUT-09, OUT-10, PLG-02).
- Stream over SRT, RIST and WebRTC (WHIP) by entering such an address as the server, also when it comes with an OBS profile. WebRTC has not been tried with a real server yet (OUT-07, UX-04).
- Stream delay of up to 15 minutes. Ending the stream still sends the rest; end it again to stop at once (OUT-12).
- Studio Mode: edit a scene in both layouts while viewers keep seeing the one on air, then put it on air with one button or a shortcut. Plugins and remote control can use it too (VID-04, EDT-09, PLG-02).
- A scene can have its own way to appear, for example a stinger only for the break scene (VID-10).
- Choose how a source appears and disappears when you show or hide it, for example with a fade or a slide. The import from OBS Studio brings these, and the own transitions of scenes, along (SRC-12, UX-04).
- Undo and redo work on the layout you are editing and leave the other one as it is. Changes that both layouts share, such as names and volume, are in both (EDT-06).
- Light colours, or the same as the computer, and text of 125% or 150%, also in menus and plugin docks (UI-07). Choose them under Look in the settings.
- Find a command, a scene or a source by name with Ctrl+K, or Cmd+K on a Mac (UX-06).
- Drag the borders between the panels to resize them. The window remembers its place, its docks and these sizes, and Reset the Layout in the View menu brings back the usual ones (UI-08, UX-05).
- A compact view for a small screen or a second monitor: preview, scene, live status, Record and Go Live. The window can also stay on top (UI-15). Both are in the View menu.
- Click the bar at the bottom to see how much time each source and plugin takes from every frame (UX-07).
- A long test of 1, 10 or 60 minutes that shows whether the computer keeps up with your scene and settings, on the Performance page (LOW-06).
- A virtual camera on Windows that shows either layout in calls and other programs, under Streams and recordings, by shortcut or by remote control (VID-06). The installer sets it up; other programs list it as "OBS Virtual Camera".
- The app looks for a new version on GitHub at each start and shows a link in the bar at the bottom. Settings can turn this off or look at once (UX-12).
- Chats and other web pages in docks beside the scenes, on Windows and macOS: Twitch, Kick or any address, in the Docks menu (UX-05).
- Lua and Python scripts of OBS Studio, in Tools, Scripts. Windows and macOS need an installed Python for the Python ones (UX-09, PLG-12).
- Plugins and scripts keep their settings: with each scene collection, with each profile and for the app. An imported OBS scene collection brings its scripts and plugin settings (PLG-02, UX-04).
- Plugins can read and change the transition, and find the last recording and replay (PLG-02).
- After a crash, the next start says so and names the log. On Windows, a crash also leaves a report in the log folder (UX-11).
- A second copy of the app no longer starts with the same settings, because it could overwrite the scenes of the first (UX-04).
- Screenshots of the layouts in use (File menu, Ctrl+Shift+S, or your own shortcut) and of a single source, saved beside the recordings (UX-02, UX-06).
- View, Show Horizontal or Show Vertical: a layout on all of a screen or in its own window. Esc closes it.
- "Click in the page" for web page sources: a window where you can click and type, for example to sign in (SRC-05).
- Plugins can take screenshots, open these windows and use both canvases (PLG-02, PLG-10).
- The computer stays awake while you stream or record.
- While you record, the free space on that disk is shown. The app warns when little is left, and completes the recording before the disk is full.
- Sources whose picture, video or font file was moved or deleted are marked, and the app names them when it starts (UI-04).
- Rename and delete scene collections and profiles in Settings (SRC-01, UX-03).
- Studio Mode stays on after a restart (VID-04).
- Plugins and remote controls can create and delete profiles, create scene collections and open the settings of a source, and hear when a stream or recording starts and ends and when a scene has fully appeared (PLG-02).
- Export a scene collection with both layouts to a file, and import it on another computer (SRC-01).
- If scenes or settings are damaged, for example by a power cut, the app uses the copy from its last start and tells you.
- Record in a higher quality than the stream, and as HEVC or AV1 if the graphics card can encode it (OUT-01, OUT-03).
- A [user guide](docs/guide.md) and a [list of tested plugins](docs/plugins.md) (PLG-06).
- An icon, and a version and name that Windows and macOS show. macOS says why the app asks for your network (PLT-05).
- Zoom into a preview with Ctrl or Command and the wheel, or two fingers on a Mac trackpad, and move with the wheel or the middle button. Lock the previews against accidental changes (EDT-01).
- Menus on the right mouse button, for sources, scenes and previews (EDT-01, UI-04).
- Copy a source into another scene or layout, shared or as a separate copy, and copy filters from one source to another (EDT-01, EDT-03).
- Duplicate scenes, and change their order (SRC-01).
- Recordings can keep the sound without any loss, for editing. Turn it on in the advanced settings (OUT-03, AUD-05).
- A package for Ubuntu 26.04, tested automatically like those for Windows and macOS (PLT-06).
- Screens and windows on Wayland desktops, the standard on Ubuntu, with **Screen or window** (SRC-02, PLT-06).
- An installer for Windows 11 on ARM. It has no scripts and no VST effects, because OBS has none there (PLT-04).
- One audio setup: choose the microphone and the sound of the computer once, in the first setup or under **Audio**. Horizontal, vertical and both use it, and the app warns when viewers would hear the same sound twice (AUD-10).
- Sign in with the browser to Twitch, YouTube, Kick and Restream, and go live without copying a stream key. Accounts stay in the system's password store, and signing out removes them. The builds cannot do this yet, because the app is not registered at the platforms: until then they hide it and use stream keys (ACC-01, ACC-02).
- Each platform has its icon in the settings, and a button that opens the website with your stream key (ACC-03).
- Stream to Restream over WebRTC by pasting its WHIP address. Not tried with Restream itself yet (ACC-04).
- A list of your scheduled streams on YouTube and Restream, with title, picture and time: pick one and go live to it (ACC-05).
- One form for title, description, category, tags, language, picture and who can watch. Each platform gets only what it knows (ACC-06).
- Your Twitch schedule: picking an entry fills in the title and category (ACC-07).
- A website with the features, downloads and install steps, in `docs/index.html` (PLT-07).

### Changed

- Each change of the app is now tested by clicking every button, menu, choice and field of the interface (UI-09).
- The start test of each build takes pictures of the window until the app closes, so that a slow computer no longer fails it (UI-01).
- A stress test sends hundreds of random commands to the app, to find crashes before you do (UI-09).
- Planned priorities now agree across the documents: scripting is P1 (UX-09, PLG-12), and WebSocket control (UX-08, PLG-11), multiple canvases (SRC-13) and streaming to several services (OUT-08) are P0.
- "Copy from horizontal" and "Start again from horizontal" now fill the whole vertical layout: large pictures lose their sides instead of leaving empty bars, and small ones such as a title stay whole. Change the cut under "Cut off" (ORI-06).
- A new source with the shape of the horizontal layout, such as a camera, also fills the vertical layout (ORI-06).
- Development: scripts fetch the pinned OBS Studio 33.0.3 source and build `libobs` and its modules (TEC-02, PLG-08).
- Development: Rust can start and stop `libobs` through generated bindings and a safe wrapper (TEC-01, TEC-02, TEC-04).
- Development: Windows and macOS builds, lint and tests run automatically on every push (PLT-01, PLT-02).
- Development: a tested scene model with separate horizontal and vertical layouts, linked sources, undo and safe saving (ORI-02 to ORI-05, EDT-03 to EDT-05, EDT-10, SRC-01, SRC-07, UX-03).
- Development: an engine that shows, records and streams both layouts at once, with one shared audio mix and separate start, stop and errors for each output. Recording and streaming are tested on Linux with x264 and a local server; hardware encoders, the replay buffer and reconnecting are not tested yet (ORI-07 to ORI-13, EDT-12, OUT-01 to OUT-06, OUT-08).
- Development: the recording test waits for late sound, which made it fail at random on computers without a graphics card (ORI-08).
- Development: scripts and automatic builds that make a Windows installer, a ZIP and a macOS disk image. They install and start on the computers of GitHub Actions, a version tag makes a draft release, and the files are not signed (PLT-01, PLT-02, PLT-05).
- Development: the automatic builds can read this repository, which uses SHA-256 objects (PLT-01, PLT-02).
- Development: the automatic Windows build installs the ATL headers that OBS needs, and the code passes the checks of Rust 1.100 (PLT-01).
- Development: the tests find `libobs` on macOS (PLT-02).
- Development: the code builds for Windows, where C enums are signed, and the automatic builds reuse an earlier build of OBS (PLT-01, PLT-02).
- Development: `scripts/test-app.sh` starts the built app, records both layouts and checks the files; it runs on Windows and macOS after every push (PLT-01, PLT-02, ORI-07).
- Development: the Windows build includes FFmpeg and the other libraries that OBS needs (PLT-01).
- Development: the automatic builds find Qt 6.11.1 for Windows (PLT-01).
- Development: the Windows package uses one Qt instead of a mix of two, which kept the app from starting (PLT-01, PLG-09).
- Development: the app finds its graphics module on macOS (PLT-02, VID-01).
- Development: the macOS app includes Syphon, without which it closed at the start (PLT-02).
- Development: the test of the app also checks that the window and the previews are drawn. It waits longer on a slow computer.
- Development: the packages include the licence of Chromium (SRC-05).
- The plan shows which parts of phase E are done, and why pausing a recording comes later.
- The README describes the current state.
- Development: a test uses every filter and transition of OBS and the slideshow, and checks the picture or the sound (SRC-08, VID-08, VID-09, AUD-07).
- Development: `plan.md` shows what GitHub Actions has tested up to phase Z.
- Development: the test of the built app gives its web page and the change of scenes more time on slow computers.
- Development: the test of the built app closes it several times soon after the start, as often as a run of GitHub Actions asks, and GitHub Actions shows the crash reports of macOS.
- Development: the automatic test on Macs records at 480p, because some of the Macs of GitHub Actions draw less than one frame a second at full size, and the test plugin takes its screenshot after the first scene has appeared (TEC-05).
- Development: the build for Ubuntu uses only its own version of Clang (TEC-05, PLT-06).
- Development: the test of the built app also records at 480p on Linux (TEC-05).
- Development: the test of the built app can close it more often than the app keeps logs (TEC-05).
- Development: `plan.md` and `docs/plugins.md` show what GitHub Actions has tested on Ubuntu (PLT-06, PLG-06).
- Development: `docs/improvements.md` lists the next improvements, with their requirement IDs.
- Downloads are installers for each system, without a ZIP file around them. The ZIP for Windows is gone (PLT-07).
- Development: the Windows ARM build reads the OBS headers without C11 atomics, which one of them uses there without including their header (PLT-04).
- Development: `docs/platforms.md` explains how to register the app at the platforms, and a stand-in for them makes it possible to test without accounts (ACC-01).
- Development: the test on Windows for ARM closes the first questions and the start menu of Windows, which covered the app, and takes its picture in time (PLT-04).

### Fixed

- Right-click menus, and the windows to choose a file, folder, colour or font, did nothing after you chose something (UI-06, SRC-02, UX-04).
- The title form saved nothing when a single Restream channel had its own title (ACC-06).
- Enter, also with Ctrl or Shift, can be a keyboard shortcut (UX-02).
- Text that you were still typing in the title form or the channel settings could be lost when you closed the page (ACC-06, UI-04).
- "Also add it to the other layout" did nothing for a source that you already had. Sources that you add or paste into the other layout now fill it like new ones (ORI-03).
- Renaming a source with a missing file or plugin no longer adds "missing file" to its name (SRC-07).
- A choice that the app refuses, such as another profile while you are live, no longer looks as if it worked (UI-10).
- A new message stays on the screen for its full time, also right after another one (UI-10).
- A name that differs from another collection or profile only in small and capital letters no longer replaces its file on Windows and macOS. A damaged profile can be deleted (SRC-01, UX-03).
- If a file could not be saved, for example because the disk was full, the app tries again when it closes (SRC-01).
- Signing in again right after a cancelled sign-in or a sign-out no longer fails or loses the new account (ACC-01).
- A scheduled stream that you picked no longer stays with a channel that you moved to another platform, and one that YouTube prepared late is used for your next stream (ACC-07).
- Go Live tells you when all your channels are switched off, and importing from OBS in the first setup no longer goes on when the import failed (ORI-11, UX-04).
- Request the Restream profile, stream-key and channel permissions during sign-in (ACC-01).
- On Ubuntu, the app no longer crashes after you remove or change an ALSA sound input whose device is missing: that kind of source is gone, and the PulseAudio one finds the same microphones (AUD-01).
- Changing a channel to another platform no longer sends the stream key of the old platform there. Enter the key of the new one (OUT-04).
- The settings of a sound no longer mix with the place and size of the picture that was selected (UI-04).
- In a small window or with large text, no button is cut off any more, such as Go Live, End stream and the settings (UI-05, UI-09, UI-11).
- The window no longer waits at the start while the password store of your computer is locked, and you are asked for its password once instead of for each channel (OUT-04).
- Buttons that ask first now do what they say. "End stream", "Replace" and "Delete" closed the question, but nothing happened (UI-05, EDT-08).
- "End stream" ends a stream at once that is still connecting. Before, the button stayed, and the stream could go live after you ended it (ORI-10, ORI-11).
- A stream also ends when its connection does not take the last pictures, and when you remove its channel in Settings (ORI-10).
- Closing the app while a stream connects no longer crashes it.
- Choosing another change between scenes no longer turns the picture black for viewers until the next scene change (VID-03).
- The settings button beside the change between scenes only appears when there are settings (UI-01).
- The window is no longer blank on Windows computers where Direct3D fails (UI-01).
- Tooltips have the colours of the window (UI-09).
- The Windows installer and uninstaller remove all files of the earlier version (PLT-05).
- A compressor that makes one sound quieter while another plays keeps working when you rename the other source (AUD-09).
- Windows of plugins, such as WebSocket Server Settings, show their texts and the icons of their buttons (PLG-10).
- Tooltips have the colours of the theme on Windows (UI-07).
- A note such as "Recording saved" no longer replaces a problem that appeared a moment before (UI-04).
- Tooltips of the main screen no longer show through pages such as Settings (UI-09).
- Streams from NVIDIA cards carry the timing data that some servers expect of a constant bitrate (OUT-01).
- Long replays at a high bitrate keep their full length (OUT-05).
- If the recording or replay of one layout cannot start, the other one still does (ORI-11).
- What a remote control or plugin changes in the scenes now shows up in the app and is saved: scenes, sources and filters that it adds, deletes, renames or sorts, filters that it turns on, off or changes, and the audio delay (UX-08, PLG-02).
- A scene collection or profile that was never changed no longer disappears when you open another one (SRC-01, UX-03).
- Lists in the settings of a source show the right choice when nobody has changed it yet, such as "Text input mode", and say when a camera or other device is not there (SRC-02).
- The level meters fall slowly, as in OBS. Before, they hardly showed the sound of videos and other files (AUD-01).
- "Add a source" also lists the sources of plugins, and less common ones such as Syphon and VLC. Before, only the usual ones were there (PLG-01).
- Plugins learn when a profile or scene collection gets another name, before a profile changes and when a replay is saved, and can pause the previews (PLG-02).
- Messages appear at the bottom of the window, so the buttons above no longer move when one comes or goes. Those that ask for a change in the settings have a button that opens them (UI-04).
- What plugins keep for a profile follows when it gets another name, and is deleted with it (UX-03, PLG-02).
- Remote controls and plugins can start the replay and the virtual camera, not only stop them (UX-08, PLG-02).
- Remote controls and plugins can change the recording folder, the size of the horizontal output and the frame rate, and find the current ones where OBS has them (UX-08, PLG-02).
- Remote controls such as Stream Deck and phone apps can start actions by the hotkey names of OBS, such as `OBSBasic.StartRecording`, and by those of sources and plugins. Before, the app said yes and did nothing. The hotkeys of plugins now also run where plugins expect it (UX-08, UX-02, PLG-02).
- Plugins can add their own canvases beside the horizontal and the vertical one. Before, they got nothing back, which can crash a plugin. The app does not save these canvases (PLG-02).
- Settings that sources and filters tell only when the app saves are kept, such as those made in the window of a VST effect. Before, they were lost when the app closed (SRC-01, AUD-06).
- On Linux, stream keys are still there after the computer restarts, if the desktop has a password store (OUT-04).
- The app no longer risks a crash when it closes, or a dock with a web page closes, while the page still starts. This was seen once on a Mac (PLG-10, UX-11).
- The sound no longer falls further and further behind on a computer that is too slow to draw every frame, and recordings stop there without a long wait (ORI-08, LOW-02).
- Web page sources also appear on Linux computers without a graphics card, such as virtual machines (SRC-05, PLT-06).
- Streaming over WebRTC (WHIP) works on Ubuntu. Before, that part was missing in the package (OUT-07, PLT-06).
- Icons that are scrolled out of view no longer appear over other parts of the window (UI-01).
- A stream key that you typed stays visible as dots in the settings when you add another channel. Before, the field looked empty, although the key was kept (OUT-04).
