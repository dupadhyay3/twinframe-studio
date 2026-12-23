#include "bridge.h"
#include "main-window.hpp"

#include <QApplication>
#include <QTimer>

#if defined(__linux__)
#include <obs-nix-platform.h>
#include <QQuickWindow>
#include <qguiapplication_platform.h>
#endif

namespace {

QApplication *app = nullptr;
MainWindow *window = nullptr;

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
	app = new QApplication(argc, argv);
#if defined(__linux__)
	obs_set_nix_platform(OBS_NIX_PLATFORM_X11_EGL);
	obs_set_nix_platform_display(tf_native_display());
#endif
}

void tf_app_destroy(void)
{
	delete app;
	app = nullptr;
}

bool tf_window_create(const char *qml_path)
{
	window = new MainWindow(QString::fromUtf8(qml_path));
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

void *tf_preview_handle(void)
{
	return reinterpret_cast<void *>(window->preview->winId());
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

void tf_preview_size(uint32_t *width, uint32_t *height)
{
	const QSize size = window->preview->pixelSize();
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
		QTimer::singleShot(quit_after_ms / 2, window, [] { window->selectScene(1); });
		QTimer::singleShot(quit_after_ms, window, [] { window->close(); });
	}
	return app->exec();
}
