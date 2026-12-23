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

// Implemented in Rust. They must not unwind.
struct tf_handlers {
	void *user;
	// The user picked a scene in the QML panel. Returns the scene now shown.
	obs_source_t *(*select_scene)(void *user, int index);
	// The preview changed size, in physical pixels.
	void (*preview_resized)(void *user, uint32_t width, uint32_t height);
};

// Creates the Qt application. Call this before starting libobs.
TF_EXPORT void tf_app_create(void);
TF_EXPORT void tf_app_destroy(void);

// Creates the main window and registers the OBS frontend API. Call this after
// starting libobs and before loading modules. Returns false if the QML failed.
TF_EXPORT bool tf_window_create(const char *qml_path);
TF_EXPORT void tf_window_show(const struct tf_handlers *handlers);
// Tells plugins that the app is closing and removes their docks.
TF_EXPORT void tf_window_close(void);
TF_EXPORT void tf_window_destroy(void);

// The native preview window, valid from tf_window_show to tf_window_destroy.
TF_EXPORT void *tf_preview_handle(void);
// The X11 display on Linux, otherwise null.
TF_EXPORT void *tf_native_display(void);
TF_EXPORT void tf_preview_size(uint32_t *width, uint32_t *height);

// The number of docks added by plugins.
TF_EXPORT int tf_dock_count(void);

// Runs until the window closes. If quit_after_ms is positive, selects the
// second scene halfway through and closes the window at that time.
TF_EXPORT int tf_app_run(int quit_after_ms);

#ifdef __cplusplus
}
#endif
