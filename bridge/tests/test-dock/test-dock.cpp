// A plugin with its own dock. It uses only the public OBS plugin API, as a
// third-party plugin would, and shows the current scene name.

#include <obs-frontend-api.h>
#include <util/config-file.h>
#include <obs-module.h>
#include <obs.hpp>

#include <QApplication>
#include <QLabel>
#include <QMouseEvent>
#include <QTimer>
#include <QVBoxLayout>

#include <atomic>
#include <cstring>
#include <thread>
#include <utility>

OBS_DECLARE_MODULE()

namespace {

QLabel *label = nullptr;

// Returns whether it is the scene that a smoke test adds.
bool showScene()
{
	obs_source_t *scene = obs_frontend_get_current_scene();
	const char *name = scene ? obs_source_get_name(scene) : "none";
	label->setText(QStringLiteral("Current scene: %1").arg(QString::fromUtf8(name)));
	blog(LOG_INFO, "[test-dock] scene: %s", name);
	const bool isTest = strcmp(name, "Test") == 0;
	obs_source_release(scene);
	return isTest;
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
	return obs_output_can_begin_data_capture(camera->output, 0) && obs_output_begin_data_capture(camera->output, 0);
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

// Stands in for the browser on Linux. The page is blue until it is clicked, and
// then yellow, like the one of scripts/test-app.sh.
namespace test_page {

struct Page {
	std::atomic_bool clicked;
};

const char *getName(void *)
{
	return "Test page";
}

void *create(obs_data_t *, obs_source_t *)
{
	return new Page{false};
}

void destroy(void *data)
{
	delete static_cast<Page *>(data);
}

uint32_t getWidth(void *)
{
	return 960;
}

uint32_t getHeight(void *)
{
	return 1080;
}

void draw(void *data, gs_effect_t *)
{
	gs_effect_t *solid = obs_get_base_effect(OBS_EFFECT_SOLID);
	const uint32_t colour = static_cast<Page *>(data)->clicked ? 0xFFFFFF00 : 0xFF0000FF;
	gs_effect_set_color(gs_effect_get_param_by_name(solid, "color"), colour);
	while (gs_effect_loop(solid, "Solid")) {
		gs_draw_sprite(nullptr, 0, getWidth(data), getHeight(data));
	}
}

void click(void *data, const obs_mouse_event *event, int32_t button, bool isRelease, uint32_t)
{
	if (button == MOUSE_LEFT && isRelease && event->x > 0 && event->y > 0) {
		static_cast<Page *>(data)->clicked = true;
	}
}

obs_properties_t *getProperties(void *)
{
	obs_properties_t *properties = obs_properties_create();
	obs_properties_add_text(properties, "url", "Address", OBS_TEXT_DEFAULT);
	return properties;
}

void registerSources()
{
	obs_source_info info = {};
	info.id = "browser_source";
	info.type = OBS_SOURCE_TYPE_INPUT;
	info.output_flags = OBS_SOURCE_VIDEO | OBS_SOURCE_CUSTOM_DRAW | OBS_SOURCE_INTERACTION;
	info.get_name = getName;
	info.create = create;
	info.destroy = destroy;
	info.get_width = getWidth;
	info.get_height = getHeight;
	info.video_render = draw;
	info.mouse_click = click;
	info.get_properties = getProperties;
	if (!obs_source_get_display_name(info.id)) {
		obs_register_source(&info);
	}
	// A type that the app does not know.
	info.id = "test_dock_picture";
	info.get_name = [](void *) {
		return "Picture of the test plugin";
	};
	obs_register_source(&info);
}

// Clicks in the window of the page, then takes a picture of it.
void test()
{
	const OBSSourceAutoRelease page = obs_get_source_by_name("Page");
	if (!page) {
		return;
	}
	obs_frontend_open_projector("StudioProgram", 0, nullptr, nullptr);
	obs_frontend_open_source_interaction(page);
	QTimer::singleShot(1500, [] {
		for (QWidget *window : QApplication::topLevelWidgets()) {
			if (window->windowTitle() != QLatin1String("Page")) {
				continue;
			}
			const QPointF middle = QRectF(window->rect()).center();
			for (const auto type : {QEvent::MouseButtonPress, QEvent::MouseButtonRelease}) {
				QMouseEvent click(type, middle, window->mapToGlobal(middle), Qt::LeftButton,
						  type == QEvent::MouseButtonPress ? Qt::LeftButton : Qt::NoButton,
						  Qt::NoModifier);
				QApplication::sendEvent(window, &click);
			}
		}
	});
	QTimer::singleShot(3000, [] {
		const OBSSourceAutoRelease page = obs_get_source_by_name("Page");
		obs_frontend_take_source_screenshot(page);
	});
}

} // namespace test_page

namespace {

size_t countCanvases()
{
	obs_frontend_canvas_list canvases = {};
	obs_frontend_get_canvases(&canvases);
	const size_t count = canvases.canvases.num;
	obs_frontend_canvas_list_free(&canvases);
	return count;
}

// Adds two canvases with a scene, and removes one. The other one stays until the
// app closes.
void addCanvases()
{
	const size_t before = countCanvases();
	obs_video_info video = {};
	obs_get_video_info(&video);
	const OBSCanvasAutoRelease removed = obs_frontend_add_canvas("Test canvas", &video, PROGRAM);
	const OBSCanvasAutoRelease kept = obs_frontend_add_canvas("Test canvas 2", &video, PROGRAM);
	const OBSSceneAutoRelease scene = obs_canvas_scene_create(kept, "Scene of the plugin");
	const size_t during = countCanvases();
	obs_canvas_remove(removed);
	const bool works = kept && scene && during == before + 2 && countCanvases() == before + 1;
	blog(works ? LOG_INFO : LOG_ERROR, "[test-dock] canvases of plugins: %s", works ? "yes" : "no");
}

// The camera runs until the first change of scenes.
void onEvent(obs_frontend_event event, void *)
{
	if (event == OBS_FRONTEND_EVENT_FINISHED_LOADING) {
		if (qEnvironmentVariableIsSet("TEST_DOCK_CRASH")) {
			*static_cast<volatile int *>(nullptr) = 0;
		}
		config_set_string(obs_frontend_get_profile_config(), "TestDock", "MadeFor", "the start");
		obs_frontend_start_virtualcam();
		addCanvases();
	} else if (event == OBS_FRONTEND_EVENT_VIRTUALCAM_STARTED) {
		blog(LOG_INFO, "[test-dock] camera started");
	} else if (event == OBS_FRONTEND_EVENT_VIRTUALCAM_STOPPED) {
		blog(LOG_INFO, "[test-dock] camera stopped");
	} else if (event == OBS_FRONTEND_EVENT_SCENE_CHANGED) {
		if (showScene()) {
			test_page::test();
		}
		if (obs_frontend_virtualcam_active()) {
			obs_frontend_stop_virtualcam();
		}
	} else if (event == OBS_FRONTEND_EVENT_TRANSITION_STOPPED) {
		blog(LOG_INFO, "[test-dock] the scene has appeared");
		// Before, the first scene still fades in.
		static bool hasPicture = false;
		if (!std::exchange(hasPicture, true)) {
			obs_frontend_take_screenshot();
		}
	} else if (event == OBS_FRONTEND_EVENT_SCREENSHOT_TAKEN) {
		char *file = obs_frontend_get_last_screenshot();
		blog(LOG_INFO, "[test-dock] screenshot: %s", file);
		bfree(file);
	} else if (event == OBS_FRONTEND_EVENT_PROFILE_CHANGING || event == OBS_FRONTEND_EVENT_PROFILE_CHANGED ||
		   event == OBS_FRONTEND_EVENT_PROFILE_RENAMED) {
		char *name = obs_frontend_get_current_profile();
		config_t *config = obs_frontend_get_profile_config();
		const char *made = config_get_string(config, "TestDock", "MadeFor");
		blog(LOG_INFO, "[test-dock] profile event %d: %s, settings made for %s", int(event), name,
		     made ? made : "none");
		if (!made && event != OBS_FRONTEND_EVENT_PROFILE_CHANGING) {
			config_set_string(config, "TestDock", "MadeFor", name);
		}
		bfree(name);
	} else if (event == OBS_FRONTEND_EVENT_SCENE_COLLECTION_CHANGED ||
		   event == OBS_FRONTEND_EVENT_SCENE_COLLECTION_RENAMED) {
		char *name = obs_frontend_get_current_scene_collection();
		blog(LOG_INFO, "[test-dock] collection event %d: %s", int(event), name);
		bfree(name);
	} else if (event == OBS_FRONTEND_EVENT_REPLAY_BUFFER_SAVING ||
		   event == OBS_FRONTEND_EVENT_REPLAY_BUFFER_SAVED) {
		char *file = obs_frontend_get_last_replay();
		blog(LOG_INFO, "[test-dock] replay event %d: %s", int(event), file ? file : "none");
		bfree(file);
		if (event == OBS_FRONTEND_EVENT_REPLAY_BUFFER_SAVED && qEnvironmentVariableIsSet("TEST_DOCK_PAUSE")) {
			obs_frontend_set_preview_enabled(false);
			QTimer::singleShot(1000, [] {
				blog(LOG_INFO, "[test-dock] previews: %s",
				     obs_frontend_preview_enabled() ? "shown" : "paused");
			});
		}
	} else if (event == OBS_FRONTEND_EVENT_EXIT) {
		blog(LOG_INFO, "[test-dock] exit");
	}
}

} // namespace

bool obs_module_load(void)
{
	test_camera::registerIfMissing();
	test_page::registerSources();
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
