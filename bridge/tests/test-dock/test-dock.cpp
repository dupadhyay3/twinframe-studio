// A plugin with its own dock. It uses only the public OBS plugin API, as a
// third-party plugin would, and shows the current scene name.

#include <obs-frontend-api.h>
#include <obs-module.h>

#include <QLabel>
#include <QVBoxLayout>

#include <atomic>
#include <cstring>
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

// The camera runs until the first change of scenes.
void onEvent(obs_frontend_event event, void *)
{
	if (event == OBS_FRONTEND_EVENT_FINISHED_LOADING) {
		if (qEnvironmentVariableIsSet("TEST_DOCK_CRASH")) {
			*static_cast<volatile int *>(nullptr) = 0;
		}
		obs_frontend_start_virtualcam();
	} else if (event == OBS_FRONTEND_EVENT_VIRTUALCAM_STARTED) {
		blog(LOG_INFO, "[test-dock] camera started");
	} else if (event == OBS_FRONTEND_EVENT_VIRTUALCAM_STOPPED) {
		blog(LOG_INFO, "[test-dock] camera stopped");
	} else if (event == OBS_FRONTEND_EVENT_SCENE_CHANGED) {
		showScene();
		if (obs_frontend_virtualcam_active()) {
			obs_frontend_stop_virtualcam();
		}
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

// Stands in for the virtual camera of a computer that has none.
namespace test_camera {

struct Camera {
	obs_output_t *output;
	std::atomic_int frames;
};

const char *getName(void *)
{
	return "Test camera";
}

void *create(obs_data_t *, obs_output_t *output)
{
	return new Camera{output, 0};
}

void destroy(void *data)
{
	delete static_cast<Camera *>(data);
}

bool start(void *data)
{
	auto *camera = static_cast<Camera *>(data);
	return obs_output_can_begin_data_capture(camera->output, 0) &&
	       obs_output_begin_data_capture(camera->output, 0);
}

void stop(void *data, uint64_t)
{
	auto *camera = static_cast<Camera *>(data);
	obs_output_end_data_capture(camera->output);
	blog(LOG_INFO, "[test-dock] camera stand-in: %d frames of %ux%u", camera->frames.load(),
	     obs_output_get_width(camera->output), obs_output_get_height(camera->output));
}

void addPicture(void *data, video_data *)
{
	static_cast<Camera *>(data)->frames++;
}

void registerIfMissing()
{
	const char *id = nullptr;
	for (size_t i = 0; obs_enum_output_types(i, &id); i++) {
		if (strcmp(id, "virtualcam_output") == 0) {
			return;
		}
	}
	obs_output_info info = {};
	info.id = "virtualcam_output";
	info.flags = OBS_OUTPUT_VIDEO;
	info.get_name = getName;
	info.create = create;
	info.destroy = destroy;
	info.start = start;
	info.stop = stop;
	info.raw_video = addPicture;
	obs_register_output(&info);
}

} // namespace test_camera

bool obs_module_load(void)
{
	test_camera::registerIfMissing();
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
