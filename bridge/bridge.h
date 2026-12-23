// C interface between the Rust application and Qt.
//
// Every function must be called on the main thread.

#pragma once

#include <obs.h>

#include <stdint.h>

#ifdef _WIN32
#define TF_EXPORT __declspec(dllexport)
#else
#define TF_EXPORT __attribute__((visibility("default")))
#endif

#ifdef __cplusplus
extern "C" {
#endif

// Implemented in Rust. They must not unwind. Layouts are 0 for horizontal and
// 1 for vertical, and positions and sizes are in physical pixels.
struct tf_handlers {
	void *user;
	// The interface or a plugin asks for something, as JSON.
	void (*command)(void *user, const char *json);
	// Runs about 30 times a second.
	void (*tick)(void *user);
	void (*preview_resized)(void *user, int layout, uint32_t width, uint32_t height);
	void (*preview_shown)(void *user, int layout, bool shown);
	// `action` is 0 for a press, 1 for a move and 2 for a release.
	void (*preview_mouse)(void *user, int layout, int action, float x, float y, bool snap);
};

// What plugins see through the OBS frontend API.
struct tf_frontend_state {
	// The scenes, in order. They are only borrowed.
	obs_source_t *const *scenes;
	size_t scene_count;
	// The scene on air.
	size_t current_scene;
	// The edited scene, in Studio Mode.
	bool studio;
	size_t preview_scene;
	// One running output of each kind, or null. They are only borrowed.
	obs_output_t *streaming;
	obs_output_t *recording;
	bool recording_paused;
	bool previews_paused;
	// Whether these could start, or have done so.
	bool has_replay;
	bool has_camera;
	obs_output_t *replay;
	obs_output_t *camera;
	const char *recording_folder;
	// The file of the newest screenshot, or an empty text.
	const char *screenshot;
	// The horizontal and the vertical one. They are only borrowed.
	obs_canvas_t *canvases[2];
	// The kind of transition that the edited scene has.
	const char *transition;
	int transition_ms;
	// Lists of names that end with null.
	const char *const *collections;
	const char *collection;
	const char *const *profiles;
	const char *profile;
};

// Sends the messages of libobs, plugins and Qt to a new file in this folder and
// to the terminal. Call this once, first. Returns the path of the file, which
// stays valid, or null if it could not be opened.
TF_EXPORT const char *tf_log_open(const char *folder);
// Adds a message of the app. Can be called on any thread.
TF_EXPORT void tf_log(bool is_error, const char *text);

// Creates the Qt application. Call this before starting libobs.
TF_EXPORT void tf_app_create(void);
// Shows a problem and waits until the user has closed the message.
TF_EXPORT void tf_show_error(const char *text);
TF_EXPORT void tf_app_destroy(void);

// Creates the main window and registers the OBS frontend API. Call this after
// starting libobs and before loading modules. Returns false if the QML failed.
// Plugins keep settings in files in `plugin_folder`, some for each profile.
TF_EXPORT bool tf_window_create(const char *qml_path, bool safe_mode, const char *plugin_folder, const char *profile);
TF_EXPORT void tf_window_show(const struct tf_handlers *handlers);
// Colours and text size of Qt Widgets. `theme` is 0 for the colours of the
// system, 1 for dark and 2 for light.
TF_EXPORT void tf_set_look(int theme, int text_percent);
// Puts the window and the docks where the command "saveWindow" said they were.
// Call this once, after loading plugins.
TF_EXPORT void tf_window_restore(const char *state);
// A web page in a dock. The place of the dock is kept with the ID.
struct tf_page {
	uint32_t id;
	const char *name;
	const char *address;
};

// Whether the browser module can show web pages. Call this after loading modules.
TF_EXPORT bool tf_has_browser(void);
// Shows a dock for each of these pages, and no others.
TF_EXPORT void tf_set_pages(const struct tf_page *pages, size_t count);
// Makes the window small, without docks, or gives it its place back.
TF_EXPORT void tf_set_compact(bool on);
// Tells plugins that the app is closing and removes their docks.
TF_EXPORT void tf_window_close(void);
TF_EXPORT void tf_window_destroy(void);

// The changed parts of the state that the QML shows, as a JSON object.
TF_EXPORT void tf_update(const char *json);
// The sound level of each source, as a JSON object.
TF_EXPORT void tf_update_levels(const char *json);
// Gives plugins what they kept with a scene collection, as JSON. Call this before
// creating its sources. They get it again with the next tf_update_frontend.
TF_EXPORT void tf_load_plugin_data(const char *json);
// Adds what plugins want to keep to this JSON. The result is valid until the
// next call.
TF_EXPORT const char *tf_save_plugin_data(const char *json);
// Tells plugins what changed.
TF_EXPORT void tf_update_frontend(const struct tf_frontend_state *state);

// The native preview window of a layout, valid until tf_window_destroy.
TF_EXPORT void *tf_preview_handle(int layout);
// The X11 display on Linux, otherwise null.
TF_EXPORT void *tf_native_display(void);
TF_EXPORT void tf_preview_size(int layout, uint32_t *width, uint32_t *height);

// Shows a source in a window of its own, where the user can click and type in it.
TF_EXPORT void tf_interact(obs_source_t *source);
// Writes a picture with 4 bytes for each pixel, the last one unused, in the format
// of the file name. Can be called on any thread. Returns false if it failed.
TF_EXPORT bool tf_save_picture(const char *file, const uint8_t *pixels, uint32_t width, uint32_t height);

// The number of docks added by plugins.
TF_EXPORT int tf_dock_count(void);

// Runs until the window closes. If quit_after_ms is positive, adds a scene
// halfway through and closes the window at that time.
TF_EXPORT int tf_app_run(int quit_after_ms);

#ifdef __cplusplus
}
#endif
