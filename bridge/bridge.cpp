#include "bridge.h"
#include "main-window.hpp"

#include <obs.h>

#include <QApplication>
#include <QMessageBox>
#include <QPalette>
#include <QStyleFactory>
#include <QThread>
#include <QTimer>

#if defined(__linux__)
#include <obs-nix-platform.h>
#include <QQuickWindow>
#include <qguiapplication_platform.h>
#endif

#if defined(__APPLE__)
void createMacApplication(); // application.mm
#endif

namespace {

QApplication *app = nullptr;
MainWindow *window = nullptr;

// Dark, to match Theme.qml. Plugin docks use this too.
void setColours()
{
	QApplication::setStyle(QStyleFactory::create(QStringLiteral("Fusion")));
	QPalette palette;
	palette.setColor(QPalette::Window, QColor(0x17171c));
	palette.setColor(QPalette::WindowText, QColor(0xf2f2f5));
	palette.setColor(QPalette::Base, QColor(0x101014));
	palette.setColor(QPalette::AlternateBase, QColor(0x1f1f26));
	palette.setColor(QPalette::Text, QColor(0xf2f2f5));
	palette.setColor(QPalette::PlaceholderText, QColor(0x9a9aa8));
	palette.setColor(QPalette::Button, QColor(0x2a2a33));
	palette.setColor(QPalette::ButtonText, QColor(0xf2f2f5));
	palette.setColor(QPalette::ToolTipBase, QColor(0x2a2a33));
	palette.setColor(QPalette::ToolTipText, QColor(0xf2f2f5));
	palette.setColor(QPalette::Highlight, QColor(0x6c63ff));
	palette.setColor(QPalette::HighlightedText, Qt::white);
	palette.setColor(QPalette::Link, QColor(0x9d97ff));
	for (const QPalette::ColorRole role : {QPalette::WindowText, QPalette::Text, QPalette::ButtonText}) {
		palette.setColor(QPalette::Disabled, role, QColor(0x6b6b78));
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
	// libobs and Qt would both change the OpenGL context of this thread, and Qt
	// crashes. On Windows and macOS, Qt uses Direct3D and Metal instead.
	QQuickWindow::setGraphicsApi(QSGRendererInterface::Software);
#endif
#if defined(__APPLE__)
	createMacApplication();
#endif
	app = new QApplication(argc, argv);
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

bool tf_window_create(const char *qml_path, bool safe_mode)
{
	obs_set_ui_task_handler(runTask);
	window = new MainWindow(QString::fromUtf8(qml_path), safe_mode);
	return window->qmlLoaded();
}

void tf_window_show(const tf_handlers *handlers)
{
	window->show();
	window->start(*handlers);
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
