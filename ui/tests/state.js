.pragma library

// What the app sends to the interface: see crates/app/src/state.rs. Recorded from
// the app, then filled in so that every part of the interface shows.
const idle = {
    "about": {
        "canInteract": true,
        "filterChoices": [
            {
                "label": "Image Mask/Blend",
                "value": "mask_filter_v2"
            },
            {
                "label": "Crop/Pad",
                "value": "crop_filter"
            },
            {
                "label": "HDR Tone Mapping (Override)",
                "value": "hdr_tonemap_filter"
            },
            {
                "label": "Compose SDR on HDR (Override)",
                "value": "sdr_on_hdr_filter"
            },
            {
                "label": "Color Correction",
                "value": "color_filter_v2"
            },
            {
                "label": "Scaling/Aspect Ratio",
                "value": "scale_filter"
            },
            {
                "label": "Scroll",
                "value": "scroll_filter"
            },
            {
                "label": "Render Delay",
                "value": "gpu_delay"
            },
            {
                "label": "Color Key",
                "value": "color_key_filter_v2"
            },
            {
                "label": "Apply LUT",
                "value": "clut_filter"
            },
            {
                "label": "Sharpen",
                "value": "sharpness_filter_v2"
            },
            {
                "label": "Chroma Key",
                "value": "chroma_key_filter_v2"
            },
            {
                "label": "Luma Key",
                "value": "luma_key_filter_v2"
            }
        ],
        "filters": [
            {
                "enabled": true,
                "id": 60,
                "name": "Colour Correction"
            },
            {
                "enabled": false,
                "id": 61,
                "name": "Crop"
            }
        ],
        "hasAudio": true,
        "hasPicture": true,
        "monitored": false,
        "name": "Colour",
        "source": 2,
        "syncOffsetMs": 0,
        "tracks": [
            true,
            false,
            false,
            false,
            false,
            false
        ]
    },
    "accounts": [
        {
            "account": "streamer",
            "address": null,
            "clientId": null,
            "code": null,
            "isReady": true,
            "isSigningIn": false,
            "label": "Twitch",
            "needsSecret": false,
            "platform": "twitch"
        },
        {
            "account": "streamer",
            "address": null,
            "clientId": null,
            "code": null,
            "isReady": true,
            "isSigningIn": false,
            "label": "YouTube",
            "needsSecret": true,
            "platform": "youtube"
        },
        {
            "account": "streamer",
            "address": null,
            "clientId": null,
            "code": null,
            "isReady": true,
            "isSigningIn": false,
            "label": "Kick",
            "needsSecret": true,
            "platform": "kick"
        },
        {
            "account": "streamer",
            "address": null,
            "clientId": null,
            "code": null,
            "isReady": true,
            "isSigningIn": false,
            "label": "Restream",
            "needsSecret": true,
            "platform": "restream"
        }
    ],
    "benchmark": null,
    "canRedo": true,
    "canUndo": true,
    "choices": [
        {
            "category": "capture",
            "kind": "xshm_input_v2",
            "label": "Display"
        },
        {
            "category": "capture",
            "kind": "v4l2_input",
            "label": "Camera"
        },
        {
            "category": "audio",
            "kind": "pulse_input_capture",
            "label": "Microphone"
        },
        {
            "category": "audio",
            "kind": "pulse_output_capture",
            "label": "Desktop audio"
        },
        {
            "category": "media",
            "kind": "image_source",
            "label": "Image"
        },
        {
            "category": "media",
            "kind": "slideshow_v2",
            "label": "Image slideshow"
        },
        {
            "category": "media",
            "kind": "ffmpeg_source",
            "label": "Video or sound file"
        },
        {
            "category": "media",
            "kind": "text_ft2_source_v2",
            "label": "Text"
        },
        {
            "category": "media",
            "kind": "color_source_v3",
            "label": "Colour"
        },
        {
            "category": "audio",
            "kind": "alsa_input_capture",
            "label": "Audio Capture Device (ALSA)"
        },
        {
            "category": "other",
            "kind": "pipewire-camera-source",
            "label": "Video Capture Device (PipeWire) (BETA)"
        }
    ],
    "collection": "Test",
    "collections": [
        "Second",
        "Test"
    ],
    "compact": false,
    "costs": null,
    "details": {
        "description": "",
        "kick_category": null,
        "language": "",
        "made_for_children": false,
        "picture": "/home/streamer/a #1.png",
        "privacy": "public",
        "restream_titles": {},
        "tags": [
            "one"
        ],
        "title": "Hello",
        "twitch_category": {
            "id": "509658",
            "name": "Just Chatting"
        },
        "youtube_category": null
    },
    "existing": [
        {
            "name": "Old photo",
            "source": 9
        }
    ],
    "filtersCopied": 2,
    "form": {
        "fields": [
            {
                "enabled": true,
                "help": "Help",
                "kind": "bool",
                "label": "Bool",
                "name": "bool"
            },
            {
                "enabled": true,
                "help": "Help",
                "kind": "int",
                "label": "Int",
                "max": 100,
                "min": 0,
                "name": "int",
                "step": 1,
                "suffix": " px"
            },
            {
                "enabled": true,
                "help": "Help",
                "kind": "float",
                "label": "Float",
                "max": 1,
                "min": 0,
                "name": "float",
                "step": 0.01,
                "suffix": ""
            },
            {
                "enabled": true,
                "help": "Help",
                "kind": "text",
                "label": "Text",
                "name": "text"
            },
            {
                "enabled": true,
                "help": "Help",
                "kind": "password",
                "label": "Password",
                "name": "password"
            },
            {
                "enabled": true,
                "help": "Help",
                "kind": "multiline",
                "label": "Multiline",
                "name": "multiline"
            },
            {
                "enabled": true,
                "help": "Help",
                "kind": "info",
                "label": "Info",
                "name": "info"
            },
            {
                "enabled": true,
                "filter": "All (*.*)",
                "help": "Help",
                "kind": "path",
                "label": "Path",
                "mode": "open",
                "name": "path"
            },
            {
                "editable": false,
                "enabled": true,
                "help": "Help",
                "kind": "list",
                "label": "List",
                "name": "list",
                "options": [
                    {
                        "label": "One",
                        "value": 1
                    },
                    {
                        "label": "Two",
                        "value": 2
                    }
                ]
            },
            {
                "editable": true,
                "enabled": true,
                "help": "Help",
                "kind": "list",
                "label": "Editable",
                "name": "editable",
                "options": [
                    {
                        "label": "One",
                        "value": 1
                    },
                    {
                        "label": "Two",
                        "value": 2
                    }
                ]
            },
            {
                "alpha": true,
                "enabled": true,
                "help": "Help",
                "kind": "colour",
                "label": "Colour",
                "name": "colour"
            },
            {
                "enabled": true,
                "help": "Help",
                "kind": "font",
                "label": "Font",
                "name": "font"
            },
            {
                "enabled": true,
                "files": true,
                "help": "Help",
                "kind": "strings",
                "label": "Strings",
                "name": "strings"
            },
            {
                "enabled": true,
                "help": "Help",
                "kind": "button",
                "label": "Button",
                "name": "button"
            },
            {
                "checkable": true,
                "enabled": true,
                "fields": [
                    {
                        "enabled": true,
                        "help": "Help",
                        "kind": "bool",
                        "label": "Inner",
                        "name": "inner"
                    }
                ],
                "help": "Help",
                "kind": "group",
                "label": "Group",
                "name": "group"
            },
            {
                "checkable": false,
                "enabled": true,
                "fields": [
                    {
                        "enabled": true,
                        "help": "Help",
                        "kind": "int",
                        "label": "Inner2",
                        "max": 9,
                        "min": 0,
                        "name": "inner2",
                        "step": 1,
                        "suffix": ""
                    }
                ],
                "help": "Help",
                "kind": "group",
                "label": "Plain",
                "name": "plain"
            }
        ],
        "filter": null,
        "source": 2
    },
    "formValues": {
        "bool": true,
        "colour": 4278233855,
        "editable": "x",
        "float": 0.5,
        "font": {
            "face": "Arial",
            "size": 20
        },
        "group": true,
        "inner": false,
        "inner2": 3,
        "int": 50,
        "list": 1,
        "multiline": "c",
        "password": "b",
        "path": "/tmp/a",
        "strings": [
            {
                "hidden": false,
                "selected": false,
                "value": "/tmp/a.png"
            }
        ],
        "text": "a"
    },
    "foundCategories": {
        "kick": {
            "found": [
                {
                    "id": "509658",
                    "name": "Just Chatting"
                }
            ],
            "words": "chat"
        },
        "twitch": {
            "found": [
                {
                    "id": "509658",
                    "name": "Just Chatting"
                }
            ],
            "words": "chat"
        },
        "youtube": {
            "found": [
                {
                    "id": "10",
                    "name": "Music"
                },
                {
                    "id": "20",
                    "name": "Gaming"
                }
            ],
            "words": ""
        }
    },
    "globalAudioFull": false,
    "gpu": 0,
    "gpus": [
        {
            "label": "One",
            "value": 0
        },
        {
            "label": "Two",
            "value": 1
        }
    ],
    "groups": [
        {
            "id": 50,
            "name": "Group"
        }
    ],
    "hardwareTest": null,
    "hasBrowser": true,
    "hasCamera": true,
    "horizontalEmpty": false,
    "hotkeys": [
        {
            "action": {
                "app": "goLive"
            },
            "group": "Stream and recording",
            "keys": "Ctrl+1",
            "label": "Go live"
        },
        {
            "action": {
                "app": "endLive"
            },
            "group": "Stream and recording",
            "keys": null,
            "label": "End the stream"
        },
        {
            "action": {
                "app": "record"
            },
            "group": "Stream and recording",
            "keys": null,
            "label": "Start or stop recording"
        },
        {
            "action": {
                "app": "pauseRecording"
            },
            "group": "Stream and recording",
            "keys": null,
            "label": "Pause or resume recording"
        },
        {
            "action": {
                "app": "splitRecording"
            },
            "group": "Stream and recording",
            "keys": null,
            "label": "Continue recording in a new file"
        },
        {
            "action": {
                "app": "addChapter"
            },
            "group": "Stream and recording",
            "keys": null,
            "label": "Add a chapter to the recording"
        },
        {
            "action": {
                "app": "saveReplay"
            },
            "group": "Stream and recording",
            "keys": null,
            "label": "Save the replay"
        },
        {
            "action": {
                "app": "screenshot"
            },
            "group": "Stream and recording",
            "keys": null,
            "label": "Save a screenshot"
        },
        {
            "action": {
                "app": "camera"
            },
            "group": "Stream and recording",
            "keys": null,
            "label": "Start or stop the virtual camera"
        },
        {
            "action": {
                "app": "studio"
            },
            "group": "Stream and recording",
            "keys": null,
            "label": "Start or end Studio Mode"
        },
        {
            "action": {
                "app": "putOnAir"
            },
            "group": "Stream and recording",
            "keys": null,
            "label": "Put the edited scene on air (Studio Mode)"
        },
        {
            "action": {
                "scene": 10
            },
            "group": "Show a scene",
            "keys": null,
            "label": "Main"
        },
        {
            "action": {
                "scene": 11
            },
            "group": "Show a scene",
            "keys": null,
            "label": "Pause"
        },
        {
            "action": {
                "sound": [
                    4,
                    "mute"
                ]
            },
            "group": "Clip",
            "keys": null,
            "label": "Mute or unmute"
        },
        {
            "action": {
                "sound": [
                    4,
                    "pushToTalk"
                ]
            },
            "group": "Clip",
            "keys": null,
            "label": "Hold to talk"
        },
        {
            "action": {
                "sound": [
                    4,
                    "pushToMute"
                ]
            },
            "group": "Clip",
            "keys": null,
            "label": "Hold to mute"
        },
        {
            "action": {
                "sound": [
                    5,
                    "mute"
                ]
            },
            "group": "Mic",
            "keys": null,
            "label": "Mute or unmute"
        },
        {
            "action": {
                "sound": [
                    5,
                    "pushToTalk"
                ]
            },
            "group": "Mic",
            "keys": null,
            "label": "Hold to talk"
        },
        {
            "action": {
                "sound": [
                    5,
                    "pushToMute"
                ]
            },
            "group": "Mic",
            "keys": null,
            "label": "Hold to mute"
        },
        {
            "action": {
                "sound": [
                    7,
                    "mute"
                ]
            },
            "group": "Desktop",
            "keys": null,
            "label": "Mute or unmute"
        },
        {
            "action": {
                "sound": [
                    7,
                    "pushToTalk"
                ]
            },
            "group": "Desktop",
            "keys": null,
            "label": "Hold to talk"
        },
        {
            "action": {
                "sound": [
                    7,
                    "pushToMute"
                ]
            },
            "group": "Desktop",
            "keys": null,
            "label": "Hold to mute"
        }
    ],
    "isScheduling": false,
    "itemCopied": true,
    "itemTransitions": [
        {
            "label": "Fade",
            "value": "fade_transition"
        },
        {
            "label": "Swipe",
            "value": "swipe_transition"
        },
        {
            "label": "Slide",
            "value": "slide_transition"
        },
        {
            "label": "Fade to Color",
            "value": "fade_to_color_transition"
        },
        {
            "label": "Luma Wipe",
            "value": "wipe_transition"
        }
    ],
    "items": [
        {
            "available": true,
            "group": null,
            "id": 24,
            "lacksFile": false,
            "linked": false,
            "locked": false,
            "name": "Slides",
            "shown": true,
            "source": 6,
            "visible": true
        },
        {
            "available": true,
            "id": 50,
            "isGroup": true,
            "linked": false,
            "locked": false,
            "name": "Group",
            "shown": true,
            "visible": true
        },
        {
            "available": true,
            "group": 50,
            "id": 23,
            "lacksFile": true,
            "linked": false,
            "locked": false,
            "name": "Clip",
            "shown": true,
            "source": 4,
            "visible": true
        },
        {
            "available": true,
            "group": 50,
            "id": 22,
            "lacksFile": false,
            "linked": false,
            "locked": false,
            "name": "Title",
            "shown": true,
            "source": 3,
            "visible": true
        },
        {
            "available": true,
            "group": null,
            "id": 21,
            "lacksFile": true,
            "linked": false,
            "locked": false,
            "name": "Photo",
            "shown": true,
            "source": 1,
            "visible": true
        },
        {
            "available": true,
            "group": null,
            "id": 20,
            "lacksFile": false,
            "linked": true,
            "locked": false,
            "name": "Colour",
            "shown": true,
            "source": 2,
            "visible": true
        }
    ],
    "layout": "horizontal",
    "log": "",
    "logFolder": "/home/streamer/.config/twinframe-studio/logs",
    "look": {
        "textPercent": 100,
        "theme": "dark"
    },
    "message": {
        "id": 1,
        "isError": true,
        "page": "settings",
        "suggestion": "720p",
        "text": "A file was moved or deleted. Choose it again in the settings of: Photo, Clip"
    },
    "mixer": [
        {
            "everywhere": true,
            "kind": "pulse_input_capture",
            "muted": false,
            "name": "Mic",
            "sameAs": "Desktop",
            "source": 5,
            "talkKey": null,
            "volume": 1
        },
        {
            "everywhere": true,
            "kind": "pulse_output_capture",
            "muted": false,
            "name": "Desktop",
            "sameAs": null,
            "source": 7,
            "talkKey": null,
            "volume": 1
        },
        {
            "everywhere": false,
            "kind": "ffmpeg_source",
            "muted": false,
            "name": "Clip",
            "sameAs": null,
            "source": 4,
            "talkKey": null,
            "volume": 1
        }
    ],
    "obsFolder": "/home/streamer/.config/obs-studio/basic/scenes",
    "obsProfileFolder": "/home/streamer/.config/obs-studio/basic/profiles",
    "outputs": [],
    "pages": [
        {
            "address": "https://example.com/",
            "id": 1,
            "name": "Chat"
        }
    ],
    "panels": {
        "left": 0,
        "mixer": 0,
        "right": 0,
        "scenes": 0
    },
    "picked": {
        "3": {
            "category": null,
            "description": "About it",
            "id": "1",
            "picture": null,
            "privacy": null,
            "time": "2030-01-01T18:00:00Z",
            "title": "Stream 1"
        }
    },
    "placeCopied": true,
    "places": [
        {
            "item": 20,
            "layout": "horizontal",
            "name": "Colour",
            "scene": 10,
            "sceneName": "Main"
        },
        {
            "item": 21,
            "layout": "horizontal",
            "name": "Photo",
            "scene": 10,
            "sceneName": "Main"
        },
        {
            "item": 22,
            "layout": "horizontal",
            "name": "Title",
            "scene": 10,
            "sceneName": "Main"
        },
        {
            "item": 23,
            "layout": "horizontal",
            "name": "Clip",
            "scene": 10,
            "sceneName": "Main"
        },
        {
            "item": 24,
            "layout": "horizontal",
            "name": "Slides",
            "scene": 10,
            "sceneName": "Main"
        },
        {
            "item": 30,
            "layout": "vertical",
            "name": "Colour",
            "scene": 10,
            "sceneName": "Main"
        },
        {
            "item": 25,
            "layout": "horizontal",
            "name": "Title",
            "scene": 11,
            "sceneName": "Pause"
        }
    ],
    "pluginFolder": "/home/streamer/.config/obs-studio/plugins",
    "plugins": [
        {
            "file": "move.so",
            "isLoaded": true,
            "name": "move-transition",
            "on": true,
            "problem": null
        }
    ],
    "previewsLocked": false,
    "previewsPaused": false,
    "profile": "Default",
    "profiles": [
        "Default",
        "Second"
    ],
    "recordingFolder": "/home/streamer/Videos",
    "restreamChannels": [
        {
            "id": 7,
            "name": "YouTube"
        }
    ],
    "safeMode": false,
    "savedKeys": [
        1
    ],
    "scene": 10,
    "scenes": [
        {
            "id": 10,
            "name": "Main"
        },
        {
            "id": 11,
            "name": "Pause"
        }
    ],
    "schedules": {
        "restream": {
            "entries": [
                {
                    "category": null,
                    "description": "About it",
                    "id": "3",
                    "picture": null,
                    "privacy": null,
                    "time": "2030-01-01T18:00:00Z",
                    "title": "Stream 3"
                },
                {
                    "category": null,
                    "description": "About it",
                    "id": "4",
                    "picture": null,
                    "privacy": null,
                    "time": "2030-01-01T18:00:00Z",
                    "title": "Stream 4"
                }
            ],
            "isLoading": false,
            "problem": null
        },
        "twitch": {
            "entries": [
                {
                    "category": {
                        "id": "509658",
                        "name": "Just Chatting"
                    },
                    "description": "About it",
                    "id": "5",
                    "picture": null,
                    "privacy": null,
                    "time": "2030-01-01T18:00:00Z",
                    "title": "Stream 5"
                },
                {
                    "category": null,
                    "description": "About it",
                    "id": "6",
                    "picture": null,
                    "privacy": null,
                    "time": "2030-01-01T18:00:00Z",
                    "title": "Stream 6"
                }
            ],
            "isLoading": false,
            "problem": null
        },
        "youtube": {
            "entries": [
                {
                    "category": null,
                    "description": "About it",
                    "id": "1",
                    "picture": null,
                    "privacy": null,
                    "time": "2030-01-01T18:00:00Z",
                    "title": "Stream 1"
                },
                {
                    "category": null,
                    "description": "About it",
                    "id": "2",
                    "picture": null,
                    "privacy": null,
                    "time": "2030-01-01T18:00:00Z",
                    "title": "Stream 2"
                }
            ],
            "isLoading": false,
            "problem": null
        }
    },
    "selected": {
        "appear": {
            "durationMs": 300,
            "kind": "fade_transition"
        },
        "crop": {
            "bottom": 0,
            "left": 0,
            "right": 0,
            "top": 0
        },
        "flip": {
            "across": false,
            "down": false
        },
        "group": null,
        "id": 20,
        "linked": false,
        "locked": false,
        "name": "Colour",
        "rect": {
            "height": 1080,
            "width": 1920,
            "x": 0,
            "y": 0
        },
        "rotation": 0,
        "source": 2,
        "vanish": null
    },
    "sentDetails": {},
    "settings": {
        "audio_bitrate_kbps": 160,
        "delay_seconds": 0,
        "destinations": [
            {
                "account": false,
                "custom_server": "rtmp://127.0.0.1:19377/live",
                "enabled": true,
                "id": 1,
                "layout": "horizontal",
                "name": "My server",
                "service": "custom"
            },
            {
                "account": false,
                "custom_server": "rtmps://example.com/app",
                "enabled": true,
                "id": 2,
                "layout": "vertical",
                "name": "Kick",
                "service": "kick"
            },
            {
                "account": true,
                "custom_server": "",
                "enabled": true,
                "id": 3,
                "layout": "horizontal",
                "name": "YouTube",
                "service": "youtube"
            },
            {
                "account": true,
                "custom_server": "",
                "enabled": true,
                "id": 4,
                "layout": "vertical",
                "name": "YouTube tall",
                "service": "youtube"
            },
            {
                "account": true,
                "custom_server": "",
                "enabled": true,
                "id": 5,
                "layout": "horizontal",
                "name": "Restream",
                "service": "restream"
            },
            {
                "account": false,
                "custom_server": "",
                "enabled": true,
                "id": 6,
                "layout": "vertical",
                "name": "Facebook",
                "service": "facebook"
            },
            {
                "account": false,
                "custom_server": "",
                "enabled": true,
                "id": 7,
                "layout": "horizontal",
                "name": "Twitch",
                "service": "twitch"
            }
        ],
        "encoder": "x264",
        "fps": 30,
        "horizontal": {
            "bitrate_kbps": 6000,
            "quality": 1080
        },
        "lossless_audio": false,
        "low_end": false,
        "mode": "both",
        "recording_codec": "hevc",
        "recording_folder": null,
        "recording_quality": "stream",
        "replay_seconds": 20,
        "separate_recording": false,
        "split_minutes": 0,
        "vertical": {
            "bitrate_kbps": 6000,
            "quality": 1080
        }
    },
    "setupDone": true,
    "showableScenes": [
        {
            "id": 11,
            "name": "Pause"
        }
    ],
    "statistics": {
        "cpu": 49,
        "diskFreeGb": null,
        "drawn": 253,
        "encoded": 0,
        "lagged": 0,
        "memoryMb": 334,
        "skipped": 0
    },
    "studio": null,
    "transition": {
        "choices": [
            {
                "label": "Cut",
                "value": "cut_transition"
            },
            {
                "label": "Fade",
                "value": "fade_transition"
            },
            {
                "label": "Swipe",
                "value": "swipe_transition"
            },
            {
                "label": "Slide",
                "value": "slide_transition"
            },
            {
                "label": "Stinger",
                "value": "obs_stinger_transition"
            },
            {
                "label": "Fade to Color",
                "value": "fade_to_color_transition"
            },
            {
                "label": "Luma Wipe",
                "value": "wipe_transition"
            }
        ],
        "durationMs": 300,
        "hasForm": false,
        "isCut": false,
        "kind": "fade_transition",
        "own": false
    },
    "updates": {
        "newVersion": "0.2.0",
        "on": false,
        "version": "0.1.0"
    },
    "verticalEmpty": false,
    "zooms": [
        1,
        1
    ]
};
