#include "frontend-api.hpp"

#include "main-window.hpp"

#include <util/platform.h>

#include <QAction>
#include <QCoreApplication>
#include <QDir>
#include <QDockWidget>
#include <QGuiApplication>
#include <QJsonDocument>
#include <QJsonObject>
#include <QPalette>
#include <QScreen>
#include <QWidget>

#include <algorithm>

namespace {

template<typename List, typename Callback> void addCallback(List &list, Callback callback, void *data)
{
	const typename List::value_type entry(callback, data);
	if (std::find(list.begin(), list.end(), entry) == list.end()) {
		list.push_back(entry);
	}
}

template<typename List, typename Callback> void removeCallback(List &list, Callback callback, void *data)
{
	const typename List::value_type entry(callback, data);
	list.erase(std::remove(list.begin(), list.end(), entry), list.end());
}

// Works on a copy, because a callback may remove itself.
template<typename List> void runSaveCallbacks(List list, obs_data_t *settings, bool saving)
{
	for (const auto &[callback, data] : list) {
		callback(settings, saving, data);
	}
}

config_t *openConfig(const std::string &folder, const char *name)
{
	config_t *config = nullptr;
	os_mkdirs(folder.c_str());
	if (config_open(&config, (folder + "/" + name).c_str(), CONFIG_OPEN_ALWAYS) != CONFIG_SUCCESS) {
		blog(LOG_ERROR, "the settings of plugins could not be opened");
		config_open_string(&config, "");
	}
	return config;
}

void closeConfig(config_t *config)
{
	if (config_num_sections(config) > 0) {
		config_save_safe(config, "tmp", nullptr);
	}
	config_close(config);
}

} // namespace

QString PluginTranslator::translate(const char *, const char *text, const char *, int) const
{
	// As in OBS, a key has no spaces.
	const QByteArray key = QByteArray(text).replace(' ', "");
	for (const obs_frontend_translate_ui_cb plugin : plugins) {
		const char *found = nullptr;
		if (plugin(key.constData(), &found)) {
			return QString::fromUtf8(found);
		}
	}
	return QString::fromUtf8(common(key.constData()));
}

const char *PluginTranslator::common(const char *key) const
{
	const char *found = nullptr;
	return text_lookup_getstr(texts, key, &found) ? found : nullptr;
}

FrontendApi::FrontendApi(MainWindow *window, QMenu *docks, QMenu *tools, bool safeMode, const char *folder,
			 const char *profile, const char *texts, Command command)
	: window(window),
	  docks(docks),
	  tools(tools),
	  command(std::move(command)),
	  safeMode(safeMode),
	  folder(folder)
{
	profileConfig = profileConfigOf(profile);
	appConfig = openConfig(folder, "global.ini");
	userConfig = openConfig(folder, "user.ini");
	translator.texts = text_lookup_create(texts);
	QCoreApplication::installTranslator(&translator);
	transitionEnd.setSingleShot(true);
	QObject::connect(&transitionEnd, &QTimer::timeout, window,
			 [this] { on_event(OBS_FRONTEND_EVENT_TRANSITION_STOPPED); });
	QObject::connect(&settingsCheck, &QTimer::timeout, window, [this] {
		takeRecordingFolder();
		showVideo(false);
	});
}

FrontendApi::~FrontendApi()
{
	for (const auto &[name, config] : profileConfigs) {
		closeConfig(config);
	}
	for (config_t *config : oldConfigs) {
		config_close(config);
	}
	closeConfig(appConfig);
	closeConfig(userConfig);
}

config_t *FrontendApi::profileConfigOf(const std::string &name)
{
	config_t *&config = profileConfigs[name];
	if (!config) {
		config = openConfig(profileFolder(name), "basic.ini");
	}
	return config;
}

void FrontendApi::sendLater(const QJsonObject &message)
{
	const QByteArray json = QJsonDocument(message).toJson(QJsonDocument::Compact);
	QMetaObject::invokeMethod(window, [this, json] { command(json); }, Qt::QueuedConnection);
}

void FrontendApi::showFolder(const std::string &path)
{
	shownFolder = path;
	config_set_string(profileConfig, "Output", "Mode", "Simple");
	config_set_string(profileConfig, "SimpleOutput", "FilePath", path.c_str());
	config_set_string(profileConfig, "AdvOut", "RecFilePath", path.c_str());
}

void FrontendApi::showVideo(bool force)
{
	obs_video_info video = {};
	if (!canvases[0] || !obs_canvas_get_video_info(canvases[0], &video)) {
		return;
	}
	const VideoValues now = {video.output_height, video.fps_num, video.fps_den};
	// Otherwise this could undo what a plugin is changing.
	if (now == shownVideo && !force) {
		return;
	}
	shownVideo = now;
	config_set_uint(profileConfig, "Video", "BaseCX", video.base_width);
	config_set_uint(profileConfig, "Video", "BaseCY", video.base_height);
	config_set_uint(profileConfig, "Video", "OutputCX", video.output_width);
	config_set_uint(profileConfig, "Video", "OutputCY", video.output_height);
	config_set_uint(profileConfig, "Video", "FPSType", 2);
	config_set_uint(profileConfig, "Video", "FPSNum", video.fps_num);
	config_set_uint(profileConfig, "Video", "FPSDen", video.fps_den);
}

void FrontendApi::takeRecordingFolder()
{
	const char *value = config_get_string(profileConfig, "SimpleOutput", "FilePath");
	const std::string path = value ? value : "";
	if (path == shownFolder) {
		return;
	}
	// The app shows the new one if it takes it.
	showFolder(shownFolder);
	if (!path.empty()) {
		sendLater({{QStringLiteral("do"), QStringLiteral("setRecordingFolder")},
			   {QStringLiteral("folder"), QString::fromStdString(path)}});
	}
}

void FrontendApi::obs_frontend_reset_video()
{
	QMetaObject::invokeMethod(window, [this] { takeVideo(); });
}

// The canvas has a fixed size, so only the size of the output and the frame rate
// can change.
void FrontendApi::takeVideo()
{
	const auto value = [this](const char *name) {
		return uint32_t(config_get_uint(profileConfig, "Video", name));
	};
	const VideoValues wanted = {value("OutputCY"), value("FPSNum"), value("FPSDen")};
	QJsonObject message{{QStringLiteral("do"), QStringLiteral("setVideo")}};
	if (wanted[0] != shownVideo[0]) {
		message[QStringLiteral("quality")] = int(wanted[0]);
	}
	if (wanted[2] > 0 && (wanted[1] != shownVideo[1] || wanted[2] != shownVideo[2])) {
		message[QStringLiteral("fps")] = qRound(double(wanted[1]) / wanted[2]);
	}
	showVideo(true);
	if (message.size() > 1) {
		sendLater(message);
	}
}

void FrontendApi::retireConfig(const std::string &name)
{
	const auto found = profileConfigs.find(name);
	if (found != profileConfigs.end()) {
		oldConfigs.push_back(found->second);
		profileConfigs.erase(found);
	}
}

void FrontendApi::renameProfile(const std::string &old, const std::string &now)
{
	const auto found = profileConfigs.find(old);
	if (found != profileConfigs.end() && config_num_sections(found->second) > 0) {
		config_save_safe(found->second, "tmp", nullptr);
	}
	retireConfig(old);
	if (!QDir().rename(QString::fromStdString(profileFolder(old)), QString::fromStdString(profileFolder(now)))) {
		blog(LOG_WARNING, "the settings of plugins could not follow the new name of the profile");
	}
}

char *FrontendApi::obs_frontend_get_current_profile_path()
{
	const std::lock_guard lock(mutex);
	return bstrdup(profileFolder(profile).c_str());
}

void FrontendApi::loadPluginData(const char *json)
{
	if (!collection.empty()) {
		on_event(OBS_FRONTEND_EVENT_SCENE_COLLECTION_CHANGING);
		on_event(OBS_FRONTEND_EVENT_SCENE_COLLECTION_CLEANUP);
		removePluginCanvases();
	}
	pluginData = obs_data_create_from_json(json);
	on_preload(pluginData);
}

QByteArray FrontendApi::savePluginData(const char *json)
{
	const OBSDataAutoRelease data = obs_data_create_from_json(json);
	on_save(data);
	return obs_data_get_json(data);
}

void FrontendApi::findTransitions()
{
	constexpr uint32_t hidden = OBS_SOURCE_CAP_DISABLED | OBS_SOURCE_CAP_OBSOLETE | OBS_SOURCE_DEPRECATED;
	const char *kind = nullptr;
	for (size_t i = 0; obs_enum_transition_types(i, &kind); i++) {
		if (!(obs_get_source_output_flags(kind) & hidden)) {
			const OBSSourceAutoRelease source =
				obs_source_create_private(kind, obs_source_get_display_name(kind), nullptr);
			transitions.emplace_back(source.Get());
		}
	}
}

size_t FrontendApi::transition() const
{
	const auto found = std::find_if(transitions.begin(), transitions.end(), [this](const OBSSource &source) {
		return obs_source_get_id(source) == transitionKind;
	});
	return std::distance(transitions.begin(), found);
}

void FrontendApi::addHotkeys()
{
	// As in OBS, every hotkey runs on the thread of the interface, where plugins
	// expect it. Without this, libobs also ignores those that remote controls ask for.
	const auto route = [](void *data, obs_hotkey_id id, bool isPress) {
		QMetaObject::invokeMethod(
			static_cast<FrontendApi *>(data)->window,
			[id, isPress] { obs_hotkey_trigger_routed_callback(id, isPress); }, Qt::QueuedConnection);
	};
	obs_hotkey_set_callback_routing_func(route, this);
	obs_hotkey_enable_callback_rerouting(true);
	const auto add = [this](const char *name, const char *label, const std::atomic_bool &state, bool before,
				std::function<void()> run) {
		Hotkey &hotkey = hotkeys.emplace_back(Hotkey{0, state, before, std::move(run)});
		const auto pressed = [](void *data, obs_hotkey_id, obs_hotkey_t *, bool isPress) {
			const Hotkey &hotkey = *static_cast<Hotkey *>(data);
			if (isPress && hotkey.state == hotkey.before) {
				hotkey.run();
			}
		};
		hotkey.id = obs_hotkey_register_frontend(name, label, pressed, &hotkey);
	};
	add("OBSBasic.StartStreaming", "Go live", streaming.active, false, [this] { send("goLive"); });
	add("OBSBasic.StopStreaming", "End the stream", streaming.active, true, [this] { send("endLive"); });
	add("OBSBasic.ForceStopStreaming", "End the stream now", streaming.active, true, [this] { send("endLive"); });
	add("OBSBasic.StartRecording", "Start recording", recording.active, false, [this] { send("startRecording"); });
	add("OBSBasic.StopRecording", "Stop recording", recording.active, true, [this] { send("stopRecording"); });
	add("OBSBasic.PauseRecording", "Pause recording", recording.active, true,
	    [this] { send("pauseRecording", true); });
	add("OBSBasic.UnpauseRecording", "Resume recording", recording.active, true,
	    [this] { send("pauseRecording", false); });
	add("OBSBasic.SplitFile", "Continue recording in a new file", recording.active, true,
	    [this] { obs_frontend_recording_split_file(); });
	add("OBSBasic.AddChapterMarker", "Add a chapter to the recording", recording.active, true,
	    [this] { obs_frontend_recording_add_chapter(nullptr); });
	add("OBSBasic.StartReplayBuffer", "Start the replay", replay.active, false, [this] { send("startReplay"); });
	add("OBSBasic.StopReplayBuffer", "Stop the replay", replay.active, true, [this] { send("stopReplay"); });
	add("OBSBasic.SaveReplayBuffer", "Save the replay", replay.active, true, [this] { send("saveReplay"); });
	add("OBSBasic.StartVirtualCam", "Start the virtual camera", camera.active, false,
	    [this] { send("startCamera"); });
	add("OBSBasic.StopVirtualCam", "Stop the virtual camera", camera.active, true, [this] { send("stopCamera"); });
	add("OBSBasic.EnablePreview", "Show the previews", previewsPaused, true,
	    [this] { send("pausePreviews", false); });
	add("OBSBasic.DisablePreview", "Pause the previews", previewsPaused, false,
	    [this] { send("pausePreviews", true); });
	add("OBSBasic.EnablePreviewProgram", "Start Studio Mode", studio, false, [this] { send("setStudio", true); });
	add("OBSBasic.DisablePreviewProgram", "End Studio Mode", studio, true, [this] { send("setStudio", false); });
	add("OBSBasic.Transition", "Put the edited scene on air", studio, true, [this] { send("putOnAir"); });
	add("OBSBasic.Screenshot", "Save a screenshot", always, true, [this] { send("takeScreenshot"); });
}

void FrontendApi::obs_frontend_get_transitions(obs_frontend_source_list *sources)
{
	const std::lock_guard lock(mutex);
	for (const OBSSource &transition : transitions) {
		if (obs_source_t *source = obs_source_get_ref(transition)) {
			da_push_back(sources->sources, &source);
		}
	}
}

obs_source_t *FrontendApi::obs_frontend_get_current_transition()
{
	const std::lock_guard lock(mutex);
	const size_t index = transition();
	return index < transitions.size() ? obs_source_get_ref(transitions[index]) : nullptr;
}

void FrontendApi::obs_frontend_set_current_transition(obs_source_t *transition)
{
	if (transition) {
		sendTransition(obs_source_get_id(transition), transitionDuration);
	}
}

void FrontendApi::obs_frontend_set_transition_duration(int duration)
{
	std::string kind;
	{
		const std::lock_guard lock(mutex);
		kind = transitionKind;
	}
	sendTransition(kind, duration);
}

void FrontendApi::sendTransition(const std::string &kind, int duration)
{
	const QJsonObject message{{QStringLiteral("do"), QStringLiteral("setTransition")},
				  {QStringLiteral("kind"), QString::fromStdString(kind)},
				  {QStringLiteral("durationMs"), duration}};
	command(QJsonDocument(message).toJson(QJsonDocument::Compact));
}

void FrontendApi::replaySaved(void *data, calldata_t *)
{
	auto *api = static_cast<FrontendApi *>(data);
	const OBSOutputAutoRelease output = api->get(api->replay);
	if (!output) {
		return;
	}
	calldata_t result = {};
	proc_handler_call(obs_output_get_proc_handler(output), "get_last_replay", &result);
	const char *path = calldata_string(&result, "path");
	{
		const std::lock_guard lock(api->mutex);
		api->lastReplay = path ? path : "";
	}
	calldata_free(&result);
	QMetaObject::invokeMethod(
		api->window,
		[api] {
			// Known only now, because shortcuts save it too.
			api->on_event(OBS_FRONTEND_EVENT_REPLAY_BUFFER_SAVING);
			api->on_event(OBS_FRONTEND_EVENT_REPLAY_BUFFER_SAVED);
		},
		Qt::QueuedConnection);
}

const char *FrontendApi::obs_frontend_get_locale_string(const char *key)
{
	const char *text = translator.common(key);
	return text ? text : key;
}

void FrontendApi::obs_frontend_push_ui_translation(obs_frontend_translate_ui_cb translate)
{
	translator.plugins.push_front(translate);
}

void FrontendApi::obs_frontend_pop_ui_translation()
{
	if (!translator.plugins.empty()) {
		translator.plugins.pop_front();
	}
}

bool FrontendApi::change(Running &running, obs_output_t *output)
{
	running.output = output ? obs_output_get_weak_output(output) : nullptr;
	const bool active = output != nullptr;
	return running.active.exchange(active) != active;
}

void FrontendApi::setIdle(std::mutex &mutex, Running &running, bool wanted, const char *kind)
{
	if (wanted == (running.idle != nullptr)) {
		return;
	}
	// Made and let go of without the lock, because both can call a plugin.
	OBSOutputAutoRelease other = wanted ? obs_output_create(kind, kind, nullptr, nullptr) : nullptr;
	const std::lock_guard lock(mutex);
	std::swap(running.idle, other);
}

void FrontendApi::update(const tf_frontend_state &state)
{
	if (hotkeys.empty()) {
		addHotkeys();
	}
	setIdle(mutex, replay, state.has_replay && !state.replay, "replay_buffer");
	setIdle(mutex, camera, state.has_camera && !state.camera, "virtualcam_output");
	const auto names = [](const char *const *list) {
		std::vector<std::string> result;
		for (; *list; list++) {
			result.emplace_back(*list);
		}
		return result;
	};
	// The old name has gone and no other one has.
	const auto isRenamed = [](const std::string &old, const char *now, const std::vector<std::string> &before,
				  const std::vector<std::string> &after) {
		return old != now && before.size() == after.size() &&
		       std::find(after.begin(), after.end(), old) == after.end();
	};
	auto newCollections = names(state.collections);
	auto newProfiles = names(state.profiles);
	const bool isCollectionRenamed = isRenamed(collection, state.collection, collections, newCollections);
	const bool isProfileRenamed = isRenamed(profile, state.profile, profiles, newProfiles);
	const bool isOtherProfile = profile != state.profile;
	if (!profile.empty() && isOtherProfile && !isProfileRenamed) {
		// Plugins still get the old settings now.
		on_event(OBS_FRONTEND_EVENT_PROFILE_CHANGING);
	}
	for (const std::string &name : profiles) {
		const bool isGone = std::find(newProfiles.begin(), newProfiles.end(), name) == newProfiles.end();
		if (isGone && isProfileRenamed && name == profile) {
			renameProfile(name, state.profile);
		} else if (isGone) {
			retireConfig(name);
		}
	}
	std::vector<obs_frontend_event> events;
	const auto note = [&events](bool changed, obs_frontend_event event) {
		if (changed) {
			events.push_back(event);
		}
	};
	// Let go of after the lock, because the last release can call a plugin.
	std::vector<OBSSource> newScenes(state.scenes, state.scenes + state.scene_count);
	{
		const std::lock_guard lock(mutex);
		if (!service) {
			service = obs_service_create_private("rtmp_custom", "Stream", nullptr);
			findTransitions();
		}
		const OBSSource before = scenes.empty() ? OBSSource() : scenes[currentScene];
		const OBSSource previewBefore = studio && previewScene < scenes.size() ? scenes[previewScene]
										       : OBSSource();
		note(newScenes != scenes, OBS_FRONTEND_EVENT_SCENE_LIST_CHANGED);
		scenes.swap(newScenes);
		currentScene = state.current_scene;
		note(currentScene < scenes.size() && scenes[currentScene] != before, OBS_FRONTEND_EVENT_SCENE_CHANGED);
		note(studio.exchange(state.studio) != state.studio,
		     state.studio ? OBS_FRONTEND_EVENT_STUDIO_MODE_ENABLED : OBS_FRONTEND_EVENT_STUDIO_MODE_DISABLED);
		previewScene = state.preview_scene;
		note(state.studio && previewScene < scenes.size() && scenes[previewScene] != previewBefore,
		     OBS_FRONTEND_EVENT_PREVIEW_SCENE_CHANGED);

		const bool isKnown = !transitionKind.empty();
		note(isKnown && transitionKind != state.transition, OBS_FRONTEND_EVENT_TRANSITION_CHANGED);
		transitionKind = state.transition;
		note(transitionDuration.exchange(state.transition_ms) != state.transition_ms && isKnown,
		     OBS_FRONTEND_EVENT_TRANSITION_DURATION_CHANGED);

		if (state.recording) {
			const OBSDataAutoRelease settings = obs_output_get_settings(state.recording);
			lastRecording = obs_data_get_string(settings, "path");
		}
		// The app learns of both at once.
		const auto starts = [&note](const Running &before, const obs_output_t *now, obs_frontend_event starting,
					    obs_frontend_event stopping) {
			note(!before.active && now, starting);
			note(before.active && !now, stopping);
		};
		starts(streaming, state.streaming, OBS_FRONTEND_EVENT_STREAMING_STARTING,
		       OBS_FRONTEND_EVENT_STREAMING_STOPPING);
		note(change(streaming, state.streaming),
		     state.streaming ? OBS_FRONTEND_EVENT_STREAMING_STARTED : OBS_FRONTEND_EVENT_STREAMING_STOPPED);
		starts(recording, state.recording, OBS_FRONTEND_EVENT_RECORDING_STARTING,
		       OBS_FRONTEND_EVENT_RECORDING_STOPPING);
		note(change(recording, state.recording),
		     state.recording ? OBS_FRONTEND_EVENT_RECORDING_STARTED : OBS_FRONTEND_EVENT_RECORDING_STOPPED);
		note(recording.active && recordingPaused != state.recording_paused,
		     state.recording_paused ? OBS_FRONTEND_EVENT_RECORDING_PAUSED
					    : OBS_FRONTEND_EVENT_RECORDING_UNPAUSED);
		recordingPaused = state.recording_paused;
		previewsPaused = state.previews_paused;
		starts(replay, state.replay, OBS_FRONTEND_EVENT_REPLAY_BUFFER_STARTING,
		       OBS_FRONTEND_EVENT_REPLAY_BUFFER_STOPPING);
		const bool isNewReplay = change(replay, state.replay);
		note(isNewReplay, state.replay ? OBS_FRONTEND_EVENT_REPLAY_BUFFER_STARTED
					       : OBS_FRONTEND_EVENT_REPLAY_BUFFER_STOPPED);
		if (isNewReplay && state.replay) {
			signal_handler_connect(obs_output_get_signal_handler(state.replay), "saved", replaySaved, this);
		}
		note(change(camera, state.camera),
		     state.camera ? OBS_FRONTEND_EVENT_VIRTUALCAM_STARTED : OBS_FRONTEND_EVENT_VIRTUALCAM_STOPPED);

		recordingFolder = state.recording_folder;
		note(lastScreenshot != state.screenshot, OBS_FRONTEND_EVENT_SCREENSHOT_TAKEN);
		lastScreenshot = state.screenshot;
		for (int layout = 0; layout < 2; layout++) {
			canvases[layout] = state.canvases[layout];
		}
		// Nothing has changed the first time.
		const bool known = !collection.empty();
		note(known && newCollections != collections, OBS_FRONTEND_EVENT_SCENE_COLLECTION_LIST_CHANGED);
		note(known && collection != state.collection, isCollectionRenamed
								      ? OBS_FRONTEND_EVENT_SCENE_COLLECTION_RENAMED
								      : OBS_FRONTEND_EVENT_SCENE_COLLECTION_CHANGED);
		collections = std::move(newCollections);
		collection = state.collection;
		note(known && newProfiles != profiles, OBS_FRONTEND_EVENT_PROFILE_LIST_CHANGED);
		note(known && profile != state.profile,
		     isProfileRenamed ? OBS_FRONTEND_EVENT_PROFILE_RENAMED : OBS_FRONTEND_EVENT_PROFILE_CHANGED);
		profiles = std::move(newProfiles);
		if (profile != state.profile) {
			profile = state.profile;
			profileConfig = profileConfigOf(profile);
		}
	}
	if (!isOtherProfile) {
		takeRecordingFolder();
	}
	if (isOtherProfile || shownFolder != state.recording_folder) {
		showFolder(state.recording_folder);
	}
	showVideo(isOtherProfile);
	// Not earlier, because the file still has the values of the last time.
	if (!settingsCheck.isActive()) {
		settingsCheck.start(1000);
	}
	dark = window->palette().color(QPalette::Window).lightness() < 128;
	if (const OBSDataAutoRelease data = std::move(pluginData)) {
		on_load(data);
	}
	for (const obs_frontend_event event : events) {
		on_event(event);
		if (event == OBS_FRONTEND_EVENT_SCENE_CHANGED) {
			transitionEnd.start(transitionDuration);
		}
	}
}

void FrontendApi::close()
{
	transitionEnd.stop();
	settingsCheck.stop();
	obs_hotkey_set_callback_routing_func(nullptr, nullptr);
	for (const Hotkey &hotkey : hotkeys) {
		obs_hotkey_unregister(hotkey.id);
	}
	hotkeys.clear();
	on_event(OBS_FRONTEND_EVENT_SCRIPTING_SHUTDOWN);
	on_event(OBS_FRONTEND_EVENT_SCENE_COLLECTION_CLEANUP);
	removePluginCanvases();
	on_event(OBS_FRONTEND_EVENT_EXIT);
	canvasRemoved.Disconnect();
	setIdle(mutex, replay, false, nullptr);
	setIdle(mutex, camera, false, nullptr);
	std::vector<OBSSource> oldScenes;
	std::vector<OBSSource> oldTransitions;
	{
		const std::lock_guard lock(mutex);
		scenes.swap(oldScenes);
		transitions.swap(oldTransitions);
		currentScene = 0;
		studio = false;
		change(streaming, nullptr);
		change(recording, nullptr);
		change(replay, nullptr);
		change(camera, nullptr);
		// Must be gone before libobs is.
		service = nullptr;
		canvases[0] = nullptr;
		canvases[1] = nullptr;
	}

	// Plugin widgets must be gone before libobs unloads the plugin code.
	const QSet<QString> ids = dockIds;
	for (const QString &id : ids) {
		obs_frontend_remove_dock(id.toUtf8().constData());
	}
}

obs_output_t *FrontendApi::get(const Running &running)
{
	const std::lock_guard lock(mutex);
	return running.idle ? obs_output_get_ref(running.idle) : obs_weak_output_get_output(running.output);
}

char *FrontendApi::copy(const std::string &text)
{
	const std::lock_guard lock(mutex);
	return bstrdup(text.c_str());
}

void FrontendApi::open(const char *name, const char *file)
{
	const QJsonObject message{{QStringLiteral("do"), QString::fromUtf8(name)},
				  {QStringLiteral("name"), QString::fromUtf8(file)}};
	// Later, because another scene collection has other scripts, and the one that
	// asks for it must return before it ends.
	QMetaObject::invokeMethod(
		window, [this, json = QJsonDocument(message).toJson(QJsonDocument::Compact)] { command(json); },
		Qt::QueuedConnection);
}

void FrontendApi::obs_frontend_recording_pause(bool pause)
{
	send("pauseRecording", pause);
}

void FrontendApi::send(const char *name, bool on)
{
	const QJsonObject message{{QStringLiteral("do"), QString::fromUtf8(name)}, {QStringLiteral("on"), on}};
	command(QJsonDocument(message).toJson(QJsonDocument::Compact));
}

bool FrontendApi::obs_frontend_recording_split_file()
{
	if (!recording.active || recordingPaused) {
		return false;
	}
	send("splitRecording");
	return true;
}

bool FrontendApi::obs_frontend_recording_add_chapter(const char *name)
{
	if (!recording.active || recordingPaused) {
		return false;
	}
	open("addChapter", name ? name : "");
	return true;
}

void FrontendApi::obs_frontend_get_scene_collections(std::vector<std::string> &names)
{
	const std::lock_guard lock(mutex);
	names = collections;
}

bool FrontendApi::obs_frontend_add_scene_collection(const char *name)
{
	{
		const std::lock_guard lock(mutex);
		if (std::find(collections.begin(), collections.end(), name) != collections.end()) {
			return false;
		}
	}
	open("openCollection", name);
	return true;
}

void FrontendApi::obs_frontend_get_profiles(std::vector<std::string> &names)
{
	const std::lock_guard lock(mutex);
	names = profiles;
}

void *FrontendApi::obs_frontend_get_main_window_handle()
{
	return reinterpret_cast<void *>(window->winId());
}

void FrontendApi::obs_frontend_get_scenes(obs_frontend_source_list *sources)
{
	const std::lock_guard lock(mutex);
	for (const OBSSource &scene : scenes) {
		if (obs_source_t *source = obs_source_get_ref(scene)) {
			da_push_back(sources->sources, &source);
		}
	}
}

obs_source_t *FrontendApi::obs_frontend_get_current_scene()
{
	const std::lock_guard lock(mutex);
	return currentScene < scenes.size() ? obs_source_get_ref(scenes[currentScene]) : nullptr;
}

obs_source_t *FrontendApi::obs_frontend_get_current_preview_scene()
{
	const std::lock_guard lock(mutex);
	return studio && previewScene < scenes.size() ? obs_source_get_ref(scenes[previewScene]) : nullptr;
}

void FrontendApi::obs_frontend_set_current_scene(obs_source_t *source)
{
	select("selectSceneAt", source);
}

void FrontendApi::select(const char *name, obs_source_t *source)
{
	qlonglong index;
	{
		const std::lock_guard lock(mutex);
		const auto scene = std::find(scenes.begin(), scenes.end(), source);
		if (scene == scenes.end()) {
			return;
		}
		index = std::distance(scenes.begin(), scene);
	}
	command(QByteArray("{\"do\":\"") + name + "\",\"index\":" + QByteArray::number(index) + "}");
}

void *FrontendApi::obs_frontend_add_tools_menu_qaction(const char *name)
{
	QAction *action = tools->addAction(QString::fromUtf8(name));
	action->setMenuRole(QAction::NoRole);
	return action;
}

void FrontendApi::obs_frontend_add_tools_menu_item(const char *name, obs_frontend_cb callback, void *data)
{
	auto *action = static_cast<QAction *>(obs_frontend_add_tools_menu_qaction(name));
	QObject::connect(action, &QAction::triggered, action, [callback, data] { callback(data); });
}

bool FrontendApi::reserveDockId(const QString &id)
{
	if (dockIds.contains(id)) {
		blog(LOG_WARNING, "Dock id '%s' is already in use", id.toUtf8().constData());
		return false;
	}
	dockIds.insert(id);
	return true;
}

bool FrontendApi::obs_frontend_add_dock_by_id(const char *id, const char *title, void *widget)
{
	const QString name = QString::fromUtf8(id);
	if (!reserveDockId(name)) {
		return false;
	}

	// OBS starts new docks hidden. They start visible here so that a test run
	// shows them.
	auto *dock = new QDockWidget(QString::fromUtf8(title), window);
	dock->setObjectName(name);
	dock->setWidget(static_cast<QWidget *>(widget));
	window->addDockWidget(Qt::RightDockWidgetArea, dock);
	docks->addAction(dock->toggleViewAction());
	return true;
}

bool FrontendApi::obs_frontend_add_custom_qdock(const char *id, void *widget)
{
	const QString name = QString::fromUtf8(id);
	if (!reserveDockId(name)) {
		return false;
	}

	// As in OBS, a custom dock manages its own menu entry.
	auto *dock = static_cast<QDockWidget *>(widget);
	dock->setObjectName(name);
	window->addDockWidget(Qt::RightDockWidgetArea, dock);
	return true;
}

void FrontendApi::obs_frontend_remove_dock(const char *id)
{
	const QString name = QString::fromUtf8(id);
	if (dockIds.remove(name)) {
		delete window->findChild<QDockWidget *>(name);
	}
}

void FrontendApi::obs_frontend_add_event_callback(obs_frontend_event_cb callback, void *data)
{
	addCallback(eventCallbacks, callback, data);
}

void FrontendApi::obs_frontend_remove_event_callback(obs_frontend_event_cb callback, void *data)
{
	removeCallback(eventCallbacks, callback, data);
}

void FrontendApi::obs_frontend_add_save_callback(obs_frontend_save_cb callback, void *data)
{
	addCallback(saveCallbacks, callback, data);
}

void FrontendApi::obs_frontend_remove_save_callback(obs_frontend_save_cb callback, void *data)
{
	removeCallback(saveCallbacks, callback, data);
}

void FrontendApi::obs_frontend_add_preload_callback(obs_frontend_save_cb callback, void *data)
{
	addCallback(preloadCallbacks, callback, data);
}

void FrontendApi::obs_frontend_remove_preload_callback(obs_frontend_save_cb callback, void *data)
{
	removeCallback(preloadCallbacks, callback, data);
}

void FrontendApi::on_load(obs_data_t *settings)
{
	runSaveCallbacks(saveCallbacks, settings, false);
}

void FrontendApi::on_preload(obs_data_t *settings)
{
	runSaveCallbacks(preloadCallbacks, settings, false);
}

void FrontendApi::on_save(obs_data_t *settings)
{
	runSaveCallbacks(saveCallbacks, settings, true);
}

OBSCanvas FrontendApi::canvas(int layout)
{
	const std::lock_guard lock(mutex);
	return canvases[layout];
}

void FrontendApi::obs_frontend_get_canvases(obs_frontend_canvas_list *list)
{
	for (int layout = 0; layout < 2; layout++) {
		if (obs_canvas_t *canvas = obs_canvas_get_ref(this->canvas(layout))) {
			da_push_back(list->canvases, &canvas);
		}
	}
	const std::lock_guard lock(mutex);
	for (const OBSCanvasAutoRelease &one : pluginCanvases) {
		if (obs_canvas_t *canvas = obs_canvas_get_ref(one)) {
			da_push_back(list->canvases, &canvas);
		}
	}
}

obs_canvas_t *FrontendApi::obs_frontend_add_canvas(const char *name, obs_video_info *video, int flags)
{
	obs_canvas_t *canvas = obs_canvas_create(name, video, flags);
	if (!canvas) {
		return nullptr;
	}
	const auto removed = [](void *data, calldata_t *params) {
		const OBSCanvas canvas = static_cast<obs_canvas_t *>(calldata_ptr(params, "canvas"));
		auto *api = static_cast<FrontendApi *>(data);
		QMetaObject::invokeMethod(api->window, [api, canvas] { api->obs_frontend_remove_canvas(canvas); });
	};
	canvasRemoved.Connect(obs_get_signal_handler(), "canvas_remove", removed, this);
	{
		const std::lock_guard lock(mutex);
		pluginCanvases.emplace_back(obs_canvas_get_ref(canvas));
	}
	on_event(OBS_FRONTEND_EVENT_CANVAS_ADDED);
	return canvas;
}

bool FrontendApi::obs_frontend_remove_canvas(obs_canvas_t *canvas)
{
	// Removed after it has left the list, because that calls this again.
	OBSCanvasAutoRelease removed;
	{
		const std::lock_guard lock(mutex);
		const auto found = std::find(pluginCanvases.begin(), pluginCanvases.end(), canvas);
		if (!canvas || found == pluginCanvases.end()) {
			return false;
		}
		removed = std::move(*found);
		pluginCanvases.erase(found);
	}
	obs_canvas_remove(removed);
	on_event(OBS_FRONTEND_EVENT_CANVAS_REMOVED);
	return true;
}

void FrontendApi::removePluginCanvases()
{
	while (!pluginCanvases.empty()) {
		obs_frontend_remove_canvas(pluginCanvases.back());
	}
}

void FrontendApi::obs_frontend_take_source_screenshot(obs_source_t *source)
{
	source ? open("takeScreenshot", obs_source_get_name(source)) : send("takeScreenshot");
}

void FrontendApi::obs_frontend_open_source_properties(obs_source_t *source)
{
	if (source) {
		open("openNamed", obs_source_get_name(source));
	}
}

void FrontendApi::obs_frontend_open_source_interaction(obs_source_t *source)
{
	QMetaObject::invokeMethod(window, [this, source = OBSSource(source)] { window->interact(source); });
}

// Without those that show one source, or several scenes at once.
void FrontendApi::obs_frontend_open_projector(const char *type, int monitor, const char *, const char *)
{
	const QByteArrayView view(type);
	if (view.isEmpty() || view == "Preview" || view == "StudioProgram") {
		QMetaObject::invokeMethod(window, [this, monitor] {
			window->showLayout(0, QGuiApplication::screens().value(monitor));
		});
	}
}

void FrontendApi::on_event(obs_frontend_event event)
{
	const auto callbacks = eventCallbacks;
	for (const auto &[callback, data] : callbacks) {
		callback(event, data);
	}
}
