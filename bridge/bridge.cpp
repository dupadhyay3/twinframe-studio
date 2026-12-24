#include "bridge.h"
#include "main-window.hpp"
#include "plugin-style.hpp"

#include <obs.h>

#include <QApplication>
#include <QImage>
#include <QMessageBox>
#include <QPalette>
#include <QQuickWindow>
#include <QStyleHints>
#include <QThread>
#include <QTimer>

#if defined(__linux__)
#include <obs-nix-platform.h>
#include <qguiapplication_platform.h>
#endif

#if defined(__APPLE__)
void createMacApplication(); // application.mm
#endif

namespace {

QApplication *app = nullptr;
MainWindow *window = nullptr;

enum class Theme { System, Dark, Light };
Theme theme = Theme::Dark;

struct Shade {
	QPalette::ColorRole role;
	QRgb dark;
	QRgb light;
};

// To match Theme.qml. Plugin docks use these too.
constexpr Shade shades[] = {
	{QPalette::Window, 0x17171c, 0xeeeef2},      {QPalette::WindowText, 0xf2f2f5, 0x1b1b21},
	{QPalette::Base, 0x101014, 0xffffff},        {QPalette::AlternateBase, 0x1f1f26, 0xf6f6f9},
	{QPalette::Text, 0xf2f2f5, 0x1b1b21},        {QPalette::PlaceholderText, 0x9a9aa8, 0x5c5c69},
	{QPalette::Button, 0x2a2a33, 0xe4e4ea},      {QPalette::ButtonText, 0xf2f2f5, 0x1b1b21},
	{QPalette::ToolTipBase, 0x2a2a33, 0xffffff}, {QPalette::ToolTipText, 0xf2f2f5, 0x1b1b21},
	{QPalette::Highlight, 0x6c63ff, 0x5b51f0},   {QPalette::HighlightedText, 0xffffff, 0xffffff},
	{QPalette::Link, 0x9d97ff, 0x5b51f0},
};

void setColours()
{
	const bool isLight =
		theme == Theme::Light ||
		(theme == Theme::System && QGuiApplication::styleHints()->colorScheme() == Qt::ColorScheme::Light);
	QPalette palette;
	for (const Shade &shade : shades) {
		palette.setColor(shade.role, QColor(isLight ? shade.light : shade.dark));
	}
	for (const QPalette::ColorRole role : {QPalette::WindowText, QPalette::Text, QPalette::ButtonText}) {
		palette.setColor(QPalette::Disabled, role, QColor(isLight ? 0x9a9aa8 : 0x6b6b78));
	}
	QApplication::setPalette(palette);
}

// Runs a task of a plugin on the thread of the window.
void runTask(obs_task_t task, void *param, bool wait)
{
	Qt::ConnectionType type = Qt::AutoConnection;
	if (wait && QThread::currentThread() != app->thread()) {
		type = Qt::BlockingQueuedConnection;
	}
	QMetaObject::invokeMethod(app, [task, param] { task(param); }, type);
}

} // namespace

void tf_app_create(void)
{
	static int argc = 1;
	static char name[] = "twinframe-studio";
	static char *argv[] = {name, nullptr};
#if defined(__linux__)
	// The preview only supports X11 on Linux.
	qputenv("QT_QPA_PLATFORM", "xcb");
#endif
	// With Direct3D, the interface stays blank on some computers. With OpenGL,
	// libobs and Qt both change the context of this thread, and Qt crashes. This
	// also leaves the graphics card to the game and the stream.
	QQuickWindow::setGraphicsApi(QSGRendererInterface::Software);
#if defined(__APPLE__)
	createMacApplication();
#endif
	// A web page needs a window of the system. The interface beside it does not.
	QCoreApplication::setAttribute(Qt::AA_DontCreateNativeWidgetSiblings);
	app = new QApplication(argc, argv);
#if defined(__linux__)
	// The desktop finds the icon with it.
	QGuiApplication::setDesktopFileName(QStringLiteral("io.github.dupadhyay3.twinframe-studio"));
#endif
	QApplication::setStyle(new PluginStyle);
	QObject::connect(QGuiApplication::styleHints(), &QStyleHints::colorSchemeChanged, app, setColours);
	setColours();
#if defined(__linux__)
	obs_set_nix_platform(OBS_NIX_PLATFORM_X11_EGL);
	obs_set_nix_platform_display(tf_native_display());
#endif
}

void tf_show_error(const char *text)
{
	QMessageBox::critical(nullptr, QStringLiteral("TwinFrame Studio"), QString::fromUtf8(text));
}

void tf_app_destroy(void)
{
	delete app;
	app = nullptr;
}

bool tf_window_create(const char *qml_path, bool safe_mode, const char *plugin_folder, const char *profile)
{
	obs_set_ui_task_handler(runTask);
	window = new MainWindow(QString::fromUtf8(qml_path), safe_mode, plugin_folder, profile);
	return window->qmlLoaded();
}

void tf_window_show(const tf_handlers *handlers)
{
	window->show();
	window->start(*handlers);
}

void tf_set_look(int newTheme, int textPercent)
{
	static const qreal normalSize = QApplication::font().pointSizeF();
	theme = Theme(newTheme);
	// Also for what the system draws, such as the title bar.
	constexpr Qt::ColorScheme schemes[] = {Qt::ColorScheme::Unknown, Qt::ColorScheme::Dark, Qt::ColorScheme::Light};
	QGuiApplication::styleHints()->setColorScheme(schemes[newTheme]);
	setColours();
	QFont font = QApplication::font();
	font.setPointSizeF(normalSize * textPercent / 100);
	QApplication::setFont(font);
	window->api->on_event(OBS_FRONTEND_EVENT_THEME_CHANGED);
}

void tf_window_restore(const char *state)
{
	window->restore(state);
}

bool tf_has_browser(void)
{
	return WebDocks::isAvailable();
}

void tf_set_pages(const tf_page *pages, size_t count)
{
	window->pages->setPages(pages, count);
}

void tf_set_compact(bool on)
{
	window->setCompact(on);
}

void tf_window_close(void)
{
	window->closePlugins();
}

void tf_window_destroy(void)
{
	delete window;
	window = nullptr;
}

void tf_update(const char *json)
{
	window->update(QString::fromUtf8(json));
}

void tf_update_levels(const char *json)
{
	window->updateLevels(QString::fromUtf8(json));
}

void tf_load_plugin_data(const char *json)
{
	window->api->loadPluginData(json);
}

const char *tf_save_plugin_data(const char *json)
{
	static QByteArray data;
	data = window->api->savePluginData(json);
	return data.constData();
}

void tf_update_frontend(const tf_frontend_state *state)
{
	window->api->update(*state);
}

void *tf_preview_handle(int layout)
{
	return reinterpret_cast<void *>(window->previews[layout]->winId());
}

void *tf_native_display(void)
{
#if defined(__linux__)
	if (auto *x11 = app->nativeInterface<QNativeInterface::QX11Application>()) {
		return x11->display();
	}
#endif
	return nullptr;
}

void tf_preview_size(int layout, uint32_t *width, uint32_t *height)
{
	const QSize size = window->previews[layout]->pixelSize();
	*width = size.width();
	*height = size.height();
}

void tf_interact(obs_source_t *source)
{
	window->interact(source);
}

bool tf_save_picture(const char *file, const uint8_t *pixels, uint32_t width, uint32_t height)
{
	const QImage image(pixels, int(width), int(height), qsizetype(width) * 4, QImage::Format_RGBX8888);
	return image.save(QString::fromUtf8(file));
}

int tf_dock_count(void)
{
	return window->api->dockCount();
}

int tf_app_run(int quit_after_ms)
{
	if (quit_after_ms > 0) {
		QTimer::singleShot(quit_after_ms / 2, window,
				   [] { window->command(QStringLiteral(R"({"do":"addScene","name":"Test"})")); });
		// Unlike `quit`, this does not ask whether to end a recording.
		QTimer::singleShot(quit_after_ms, window, [] { QCoreApplication::exit(); });
	}
	return app->exec();
}
