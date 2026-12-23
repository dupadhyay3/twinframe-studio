#include "frontend-api.hpp"

#include <QAction>
#include <QDockWidget>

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

FrontendApi::FrontendApi(QMainWindow *window, QMenu *docks, QMenu *tools, Command command)
	: window(window),
	  docks(docks),
	  tools(tools),
	  command(std::move(command))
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

void FrontendApi::update(const tf_frontend_state &state)
{
	const std::vector<OBSSource> newScenes(state.scenes, state.scenes + state.scene_count);
	const OBSSource before = scenes.empty() ? OBSSource() : scenes[currentScene];
	const bool listChanged = newScenes != scenes;
	scenes = newScenes;
	currentScene = state.current_scene;
	if (listChanged) {
		on_event(OBS_FRONTEND_EVENT_SCENE_LIST_CHANGED);
	}
	if (currentScene < scenes.size() && scenes[currentScene] != before) {
		on_event(OBS_FRONTEND_EVENT_SCENE_CHANGED);
	}

	const auto change = [this](bool &current, bool next, obs_frontend_event on, obs_frontend_event off) {
		if (current != next) {
			current = next;
			on_event(next ? on : off);
		}
	};
	change(streaming, state.streaming, OBS_FRONTEND_EVENT_STREAMING_STARTED, OBS_FRONTEND_EVENT_STREAMING_STOPPED);
	change(recording, state.recording, OBS_FRONTEND_EVENT_RECORDING_STARTED, OBS_FRONTEND_EVENT_RECORDING_STOPPED);
	change(replay, state.replay, OBS_FRONTEND_EVENT_REPLAY_BUFFER_STARTED,
	       OBS_FRONTEND_EVENT_REPLAY_BUFFER_STOPPED);
}

void FrontendApi::close()
{
	on_event(OBS_FRONTEND_EVENT_SCRIPTING_SHUTDOWN);
	on_event(OBS_FRONTEND_EVENT_EXIT);
	scenes.clear();
	currentScene = 0;

	// Plugin widgets must be gone before libobs unloads the plugin code.
	const QSet<QString> ids = dockIds;
	for (const QString &id : ids) {
		obs_frontend_remove_dock(id.toUtf8().constData());
	}
}

void *FrontendApi::obs_frontend_get_main_window_handle()
{
	return reinterpret_cast<void *>(window->winId());
}

void FrontendApi::obs_frontend_get_scenes(obs_frontend_source_list *sources)
{
	for (const OBSSource &scene : scenes) {
		if (obs_source_t *source = obs_source_get_ref(scene)) {
			da_push_back(sources->sources, &source);
		}
	}
}

obs_source_t *FrontendApi::obs_frontend_get_current_scene()
{
	return currentScene < scenes.size() ? obs_source_get_ref(scenes[currentScene]) : nullptr;
}

void FrontendApi::obs_frontend_set_current_scene(obs_source_t *source)
{
	const auto scene = std::find(scenes.begin(), scenes.end(), source);
	if (scene != scenes.end()) {
		const auto index = std::distance(scenes.begin(), scene);
		command("{\"do\":\"selectSceneAt\",\"index\":" + QByteArray::number(qlonglong(index)) + "}");
	}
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
