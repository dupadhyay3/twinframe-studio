#pragma once

#include "bridge.h"

#include <obs.hpp>
#include <obs-frontend-internal.hpp>
#include <util/config-file.h>
#include <util/util.hpp>

#include <QJsonObject>
#include <QMainWindow>
#include <QMenu>
#include <QSet>
#include <QTimer>
#include <QTranslator>

#include <array>
#include <atomic>
#include <deque>
#include <functional>
#include <map>
#include <mutex>
#include <string>
#include <utility>
#include <vector>

class MainWindow;

// Finds the texts of plugin windows, which name them by a key.
class PluginTranslator : public QTranslator {
public:
	QString translate(const char *context, const char *text, const char *, int) const override;
	bool isEmpty() const override { return false; }

	// The text of OBS itself for a key, or null.
	const char *common(const char *key) const;

	// The newest plugin that builds a window comes first.
	std::deque<obs_frontend_translate_ui_cb> plugins;
	// Texts that plugins expect in every OBS.
	TextLookup texts;
};

// The OBS frontend API for plugins (PLG-02): docks, menus, events, settings,
// scenes, transitions, and starting and stopping outputs. Scenes are those of the horizontal
// layout. Every other call is answered as an idle app would, and does nothing.
//
// Plugins such as obs-websocket call this from their own threads, so `mutex`
// guards what `update` changes. It is never held during a callback.
class FrontendApi : public obs_frontend_callbacks {
public:
	using Command = std::function<void(const QByteArray &json)>;

	// Plugins keep their settings in files in `folder`. `texts` is the text file
	// of OBS.
	FrontendApi(MainWindow *window, QMenu *docks, QMenu *tools, bool safeMode, const char *folder,
		    const char *profile, const char *texts, Command command);
	~FrontendApi() override;

	int dockCount() const { return dockIds.size(); }
	void update(const tf_frontend_state &state);
	bool isBusy() const { return streaming.active || recording.active; }
	void close();
	// What plugins keep with a scene collection, as JSON. They get it before its
	// sources exist, and again with the next `update`.
	void loadPluginData(const char *json);
	// Adds what they want to keep to this JSON.
	QByteArray savePluginData(const char *json);

	// Empty until the first `update`.
	OBSCanvas canvas(int layout);

	void *obs_frontend_get_main_window() override { return window; }
	void *obs_frontend_get_main_window_handle() override;
	void *obs_frontend_get_system_tray() override { return nullptr; }

	void obs_frontend_get_scenes(obs_frontend_source_list *) override;
	obs_source_t *obs_frontend_get_current_scene() override;
	void obs_frontend_set_current_scene(obs_source_t *source) override;

	void obs_frontend_get_transitions(obs_frontend_source_list *) override;
	obs_source_t *obs_frontend_get_current_transition() override;
	void obs_frontend_set_current_transition(obs_source_t *transition) override;
	int obs_frontend_get_transition_duration() override { return transitionDuration; }
	void obs_frontend_set_transition_duration(int duration) override;
	void obs_frontend_release_tbar() override {}
	int obs_frontend_get_tbar_position() override { return 0; }
	void obs_frontend_set_tbar_position(int) override {}

	void obs_frontend_get_scene_collections(std::vector<std::string> &names) override;
	char *obs_frontend_get_current_scene_collection() override { return copy(collection); }
	void obs_frontend_set_current_scene_collection(const char *name) override { open("openCollection", name); }
	bool obs_frontend_add_scene_collection(const char *name) override;

	void obs_frontend_get_profiles(std::vector<std::string> &names) override;
	char *obs_frontend_get_current_profile() override { return copy(profile); }
	char *obs_frontend_get_current_profile_path() override;
	void obs_frontend_set_current_profile(const char *name) override { open("openProfile", name); }
	// A new one starts with the settings of the open one.
	void obs_frontend_create_profile(const char *name) override { open("openProfile", name); }
	void obs_frontend_duplicate_profile(const char *name) override { open("openProfile", name); }
	void obs_frontend_delete_profile(const char *name) override { open("deleteProfile", name); }

	void obs_frontend_streaming_start() override { send("goLive"); }
	void obs_frontend_streaming_stop() override { send("endLive"); }
	bool obs_frontend_streaming_active() override { return streaming.active; }

	void obs_frontend_recording_start() override { send("startRecording"); }
	void obs_frontend_recording_stop() override { send("stopRecording"); }
	bool obs_frontend_recording_active() override { return recording.active; }
	void obs_frontend_recording_pause(bool pause) override;
	bool obs_frontend_recording_paused() override { return recordingPaused; }
	bool obs_frontend_recording_split_file() override;
	bool obs_frontend_recording_add_chapter(const char *name) override;

	void obs_frontend_replay_buffer_start() override { send("startReplay"); }
	void obs_frontend_replay_buffer_save() override { send("saveReplay"); }
	void obs_frontend_replay_buffer_stop() override { send("stopReplay"); }
	bool obs_frontend_replay_buffer_active() override { return replay.active; }

	void *obs_frontend_add_tools_menu_qaction(const char *name) override;
	void obs_frontend_add_tools_menu_item(const char *name, obs_frontend_cb callback, void *data) override;

	bool obs_frontend_add_dock_by_id(const char *id, const char *title, void *widget) override;
	void obs_frontend_remove_dock(const char *id) override;
	bool obs_frontend_add_custom_qdock(const char *id, void *dock) override;

	void obs_frontend_add_event_callback(obs_frontend_event_cb callback, void *data) override;
	void obs_frontend_remove_event_callback(obs_frontend_event_cb callback, void *data) override;

	obs_output_t *obs_frontend_get_streaming_output() override { return get(streaming); }
	obs_output_t *obs_frontend_get_recording_output() override { return get(recording); }
	obs_output_t *obs_frontend_get_replay_buffer_output() override { return get(replay); }

	config_t *obs_frontend_get_profile_config() override { return profileConfig; }
	config_t *obs_frontend_get_app_config() override { return appConfig; }
	config_t *obs_frontend_get_user_config() override { return userConfig; }

	void obs_frontend_open_projector(const char *type, int monitor, const char *geometry,
					 const char *name) override;
	void obs_frontend_save() override { send("savePlugins"); }
	void obs_frontend_defer_save_begin() override {}
	void obs_frontend_defer_save_end() override {}
	void obs_frontend_add_save_callback(obs_frontend_save_cb callback, void *data) override;
	void obs_frontend_remove_save_callback(obs_frontend_save_cb callback, void *data) override;
	void obs_frontend_add_preload_callback(obs_frontend_save_cb callback, void *data) override;
	void obs_frontend_remove_preload_callback(obs_frontend_save_cb callback, void *data) override;

	void obs_frontend_push_ui_translation(obs_frontend_translate_ui_cb translate) override;
	void obs_frontend_pop_ui_translation() override;

	// An empty one: stream keys are not for plugins (OUT-04).
	obs_service_t *obs_frontend_get_streaming_service() override { return service; }
	void obs_frontend_set_streaming_service(obs_service_t *) override {}
	void obs_frontend_save_streaming_service() override {}

	bool obs_frontend_preview_program_mode_active() override { return studio; }
	void obs_frontend_set_preview_program_mode(bool enable) override { send("setStudio", enable); }
	void obs_frontend_preview_program_trigger_transition() override { send("putOnAir"); }

	bool obs_frontend_preview_enabled() override { return !previewsPaused; }
	void obs_frontend_set_preview_enabled(bool enable) override { send("pausePreviews", !enable); }

	obs_source_t *obs_frontend_get_current_preview_scene() override;
	void obs_frontend_set_current_preview_scene(obs_source_t *scene) override { select("selectPreviewAt", scene); }

	void on_load(obs_data_t *settings) override;
	void on_preload(obs_data_t *settings) override;
	void on_save(obs_data_t *settings) override;
	void on_event(obs_frontend_event event) override;

	void obs_frontend_take_screenshot() override { send("takeScreenshot"); }
	void obs_frontend_take_source_screenshot(obs_source_t *source) override;

	obs_output_t *obs_frontend_get_virtualcam_output() override { return get(camera); }
	void obs_frontend_start_virtualcam() override { send("startCamera"); }
	void obs_frontend_stop_virtualcam() override { send("stopCamera"); }
	bool obs_frontend_virtualcam_active() override { return camera.active; }

	void obs_frontend_reset_video() override;

	void obs_frontend_open_source_properties(obs_source_t *source) override;
	// Both are in the same panel.
	void obs_frontend_open_source_filters(obs_source_t *source) override
	{
		obs_frontend_open_source_properties(source);
	}
	void obs_frontend_open_source_interaction(obs_source_t *source) override;
	// The place is in the same panel too.
	void obs_frontend_open_sceneitem_edit_transform(obs_sceneitem_t *item) override
	{
		obs_frontend_open_source_properties(obs_sceneitem_get_source(item));
	}

	char *obs_frontend_get_current_record_output_path() override { return copy(recordingFolder); }
	const char *obs_frontend_get_locale_string(const char *key) override;

	bool obs_frontend_is_theme_dark() override { return dark; }

	char *obs_frontend_get_last_recording() override { return copy(lastRecording); }
	char *obs_frontend_get_last_screenshot() override { return copy(lastScreenshot); }
	char *obs_frontend_get_last_replay() override { return copy(lastReplay); }

	void obs_frontend_add_undo_redo_action(const char *, const undo_redo_cb, const undo_redo_cb, const char *,
					       const char *, bool) override
	{
	}

	// Those of plugins last until another scene collection opens. The app does not
	// save them.
	obs_canvas_t *obs_frontend_add_canvas(const char *name, obs_video_info *video, int flags) override;
	bool obs_frontend_remove_canvas(obs_canvas_t *canvas) override;
	void obs_frontend_get_canvases(obs_frontend_canvas_list *) override;

	void obs_frontend_copy_sceneitem(obs_sceneitem_t *) override {}
	bool obs_frontend_can_paste_sceneitem(bool) override { return false; }
	void obs_frontend_paste_sceneitem(obs_scene_t *, bool) override {}
	bool obs_frontend_is_safe_mode_enabled() override { return safeMode; }

private:
	template<typename Callback> using Callbacks = std::vector<std::pair<Callback, void *>>;

	struct Running {
		std::atomic<bool> active = false;
		OBSWeakOutputAutoRelease output;
		// Stands for the output while it does not run, because plugins and
		// remote controls only start what has one. It never starts itself.
		OBSOutputAutoRelease idle;
	};

	static void setIdle(std::mutex &mutex, Running &running, bool wanted, const char *kind);

	// Creates a source of each kind of transition that modules offer. Plugins
	// only use them as names: the engine has its own.
	void findTransitions();
	// Remote controls and plugins start these actions by the names that OBS gives
	// its hotkeys. They have no keys: those of the user are the app's own (UX-02).
	void addHotkeys();
	size_t transition() const;
	void sendTransition(const std::string &kind, int duration);
	config_t *profileConfigOf(const std::string &name);
	// Some plugins read these settings there, and change them there.
	// The app shows its own values, and takes over those that differ later.
	void showFolder(const std::string &path);
	void showVideo(bool force);
	void takeRecordingFolder();
	void takeVideo();
	void sendLater(const QJsonObject &message);
	// What plugins keep for a profile follows its name.
	void renameProfile(const std::string &old, const std::string &now);
	void retireConfig(const std::string &name);
	// On the thread that wrote the replay.
	static void replaySaved(void *data, calldata_t *);

	void removePluginCanvases();
	bool reserveDockId(const QString &id);
	// Returns whether the output started or stopped.
	static bool change(Running &running, obs_output_t *output);
	obs_output_t *get(const Running &running);
	char *copy(const std::string &text);
	void open(const char *command, const char *name);
	void send(const char *name, bool on);
	void select(const char *command, obs_source_t *scene);
	void send(const char *name) { command(QByteArray("{\"do\":\"") + name + "\"}"); }

	MainWindow *window;
	QMenu *docks;
	QMenu *tools;
	QSet<QString> dockIds;
	Command command;
	std::vector<OBSSource> scenes;
	std::vector<OBSSource> transitions;
	struct Hotkey {
		obs_hotkey_id id;
		// It does nothing unless this has the value that it changes.
		const std::atomic_bool &state;
		bool before;
		std::function<void()> run;
	};
	const std::atomic_bool always = true;
	// Each stays in its place, because libobs points to it.
	std::deque<Hotkey> hotkeys;
	std::string transitionKind;
	std::atomic_int transitionDuration = 0;
	// Runs until the scene on air has fully appeared.
	QTimer transitionEnd;
	// Nothing tells when a plugin has changed the recording folder.
	QTimer settingsCheck;
	std::string shownFolder;
	// The height of the output, and the frame rate as a fraction.
	using VideoValues = std::array<uint32_t, 3>;
	VideoValues shownVideo = {};
	std::atomic_bool dark = true;
	std::string lastRecording;
	std::string lastReplay;
	std::string lastScreenshot;
	OBSCanvas canvases[2];
	std::vector<OBSCanvasAutoRelease> pluginCanvases;
	// A plugin can also remove its canvas without the frontend API.
	OBSSignal canvasRemoved;
	OBSDataAutoRelease pluginData;
	PluginTranslator translator;
	size_t currentScene = 0;
	size_t previewScene = 0;
	std::atomic_bool studio = false;
	Running streaming;
	Running recording;
	std::atomic_bool recordingPaused = false;
	std::atomic_bool previewsPaused = false;
	Running replay;
	Running camera;
	std::string recordingFolder;
	std::vector<std::string> collections;
	std::string collection;
	std::vector<std::string> profiles;
	std::string profile;
	const bool safeMode;
	std::mutex mutex;
	OBSServiceAutoRelease service;

	const std::string folder;
	std::string profileFolder(const std::string &name) const { return folder + "/profiles/" + name; }
	// Stay open, because plugins may still use an earlier one.
	std::map<std::string, config_t *> profileConfigs;
	// Those of renamed and deleted profiles, open for the same reason.
	std::vector<config_t *> oldConfigs;
	config_t *profileConfig = nullptr;
	config_t *appConfig = nullptr;
	config_t *userConfig = nullptr;

	Callbacks<obs_frontend_event_cb> eventCallbacks;
	Callbacks<obs_frontend_save_cb> saveCallbacks;
	Callbacks<obs_frontend_save_cb> preloadCallbacks;
};
