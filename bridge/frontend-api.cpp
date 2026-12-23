#include "frontend-api.hpp"

#include <QAction>
#include <QDockWidget>
#include <QJsonDocument>
#include <QJsonObject>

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

} // namespace

FrontendApi::FrontendApi(QMainWindow *window, QMenu *docks, QMenu *tools, bool safeMode, Command command)
	: window(window),
	  docks(docks),
	  tools(tools),
	  command(std::move(command)),
	  safeMode(safeMode)
{
	config_open_string(&profileConfig, "");
	config_open_string(&appConfig, "");
	config_open_string(&userConfig, "");
}

FrontendApi::~FrontendApi()
{
	config_close(profileConfig);
	config_close(appConfig);
	config_close(userConfig);
}

bool FrontendApi::change(Running &running, obs_output_t *output)
{
	running.output = output ? obs_output_get_weak_output(output) : nullptr;
	const bool active = output != nullptr;
	return running.active.exchange(active) != active;
}

void FrontendApi::update(const tf_frontend_state &state)
{
	const auto names = [](const char *const *list) {
		std::vector<std::string> result;
		for (; *list; list++) {
			result.emplace_back(*list);
		}
		return result;
	};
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

		note(change(streaming, state.streaming),
		     state.streaming ? OBS_FRONTEND_EVENT_STREAMING_STARTED : OBS_FRONTEND_EVENT_STREAMING_STOPPED);
		note(change(recording, state.recording),
		     state.recording ? OBS_FRONTEND_EVENT_RECORDING_STARTED : OBS_FRONTEND_EVENT_RECORDING_STOPPED);
		note(recording.active && recordingPaused != state.recording_paused,
		     state.recording_paused ? OBS_FRONTEND_EVENT_RECORDING_PAUSED
					    : OBS_FRONTEND_EVENT_RECORDING_UNPAUSED);
		recordingPaused = state.recording_paused;
		note(change(replay, state.replay), state.replay ? OBS_FRONTEND_EVENT_REPLAY_BUFFER_STARTED
								: OBS_FRONTEND_EVENT_REPLAY_BUFFER_STOPPED);
		note(change(camera, state.camera),
		     state.camera ? OBS_FRONTEND_EVENT_VIRTUALCAM_STARTED : OBS_FRONTEND_EVENT_VIRTUALCAM_STOPPED);

		recordingFolder = state.recording_folder;
		// Nothing has changed the first time.
		const bool known = !collection.empty();
		auto newCollections = names(state.collections);
		note(known && newCollections != collections, OBS_FRONTEND_EVENT_SCENE_COLLECTION_LIST_CHANGED);
		note(known && collection != state.collection, OBS_FRONTEND_EVENT_SCENE_COLLECTION_CHANGED);
		collections = std::move(newCollections);
		collection = state.collection;
		auto newProfiles = names(state.profiles);
		note(known && newProfiles != profiles, OBS_FRONTEND_EVENT_PROFILE_LIST_CHANGED);
		note(known && profile != state.profile, OBS_FRONTEND_EVENT_PROFILE_CHANGED);
		profiles = std::move(newProfiles);
		profile = state.profile;
	}
	for (const obs_frontend_event event : events) {
		on_event(event);
	}
}

void FrontendApi::close()
{
	on_event(OBS_FRONTEND_EVENT_SCRIPTING_SHUTDOWN);
	on_event(OBS_FRONTEND_EVENT_EXIT);
	std::vector<OBSSource> oldScenes;
	{
		const std::lock_guard lock(mutex);
		scenes.swap(oldScenes);
		currentScene = 0;
		studio = false;
		change(streaming, nullptr);
		change(recording, nullptr);
		change(replay, nullptr);
		change(camera, nullptr);
		// Must be gone before libobs is.
		service = nullptr;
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
	return obs_weak_output_get_output(running.output);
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
	command(QJsonDocument(message).toJson(QJsonDocument::Compact));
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

void FrontendApi::on_event(obs_frontend_event event)
{
	const auto callbacks = eventCallbacks;
	for (const auto &[callback, data] : callbacks) {
		callback(event, data);
	}
}
