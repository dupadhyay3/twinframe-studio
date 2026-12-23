// A plugin with its own dock. It uses only the public OBS plugin API, as a
// third-party plugin would, and shows the current scene name.

#include <obs-frontend-api.h>
#include <obs-module.h>

#include <QLabel>
#include <QVBoxLayout>

#include <thread>

OBS_DECLARE_MODULE()

namespace {

QLabel *label = nullptr;

void showScene()
{
	obs_source_t *scene = obs_frontend_get_current_scene();
	const char *name = scene ? obs_source_get_name(scene) : "none";
	label->setText(QStringLiteral("Current scene: %1").arg(QString::fromUtf8(name)));
	blog(LOG_INFO, "[test-dock] scene: %s", name);
	obs_source_release(scene);
}

void onEvent(obs_frontend_event event, void *)
{
	if (event == OBS_FRONTEND_EVENT_SCENE_CHANGED) {
		showScene();
	} else if (event == OBS_FRONTEND_EVENT_EXIT) {
		blog(LOG_INFO, "[test-dock] exit");
	}
}

} // namespace

// Plugins use this to change their widgets from another thread.
bool tasksWork()
{
	bool onWindowThread = false;
	const auto check = [](void *result) {
		*static_cast<bool *>(result) = obs_in_task_thread(OBS_TASK_UI);
	};
	obs_queue_task(OBS_TASK_UI, check, &onWindowThread, true);
	std::thread([] {
		const auto log = [](void *) {
			blog(LOG_INFO, "[test-dock] task on the window thread: %s",
			     obs_in_task_thread(OBS_TASK_UI) ? "yes" : "no");
		};
		obs_queue_task(OBS_TASK_UI, log, nullptr, true);
	}).detach();
	return onWindowThread;
}

bool obs_module_load(void)
{
	if (!tasksWork()) {
		return false;
	}
	auto *widget = new QWidget;
	auto *layout = new QVBoxLayout(widget);
	label = new QLabel(QStringLiteral("Current scene: none"));
	layout->addWidget(label);
	layout->addStretch();
	if (!obs_frontend_add_dock_by_id("test-dock", "Test plugin dock", widget)) {
		delete widget;
		return false;
	}
	obs_frontend_add_event_callback(onEvent, nullptr);
	return true;
}

void obs_module_unload(void)
{
	obs_frontend_remove_event_callback(onEvent, nullptr);
}
