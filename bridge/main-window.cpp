#include "main-window.hpp"

#include <QCloseEvent>
#include <QCoreApplication>
#include <QMenuBar>
#include <QQmlError>
#include <QQuickItem>
#include <QVBoxLayout>

Preview::Preview(QWidget *parent) : QWidget(parent)
{
	setAttribute(Qt::WA_NativeWindow);
	setAttribute(Qt::WA_DontCreateNativeAncestors);
	setAttribute(Qt::WA_PaintOnScreen);
	setAttribute(Qt::WA_StaticContents);
	setAttribute(Qt::WA_NoSystemBackground);
	setAttribute(Qt::WA_OpaquePaintEvent);
	setMinimumSize(320, 180);
}

void Preview::resizeEvent(QResizeEvent *event)
{
	QWidget::resizeEvent(event);
	emit resized(pixelSize());
}

MainWindow::MainWindow(const QString &qmlPath) : panel(new QQuickWidget)
{
	setWindowTitle(QStringLiteral("TwinFrame Studio"));
	resize(1280, 720);

	auto *centre = new QWidget(this);
	auto *layout = new QVBoxLayout(centre);
	layout->setContentsMargins(0, 0, 0, 0);
	layout->setSpacing(0);
	preview = new Preview(centre);
	layout->addWidget(preview, 1);
	panel->setParent(centre);
	panel->setFixedHeight(96);
	panel->setResizeMode(QQuickWidget::SizeRootObjectToView);
	layout->addWidget(panel);
	setCentralWidget(centre);

	QMenu *docks = menuBar()->addMenu(tr("Docks"));
	QMenu *tools = menuBar()->addMenu(tr("Tools"));
	api = new FrontendApi(this, docks, tools);
	// The API library takes ownership of the callbacks.
	obs_frontend_set_callbacks_internal(api);

	panel->setSource(QUrl::fromLocalFile(qmlPath));
	for (const QQmlError &error : panel->errors()) {
		blog(LOG_ERROR, "%s", error.toString().toUtf8().constData());
	}

	if (QQuickItem *root = panel->rootObject()) {
		connect(root, SIGNAL(sceneChosen(int)), this, SLOT(selectScene(int)));
	}
	connect(preview, &Preview::resized, this, [this](QSize pixels) {
		if (handlers.preview_resized) {
			handlers.preview_resized(handlers.user, pixels.width(), pixels.height());
		}
	});
}

MainWindow::~MainWindow()
{
	obs_frontend_set_callbacks_internal(nullptr);
}

void MainWindow::closeEvent(QCloseEvent *event)
{
	// Closing would destroy the preview window while libobs still draws in it.
	// Leave the event loop instead; tf_window_destroy removes the window.
	event->ignore();
	QCoreApplication::quit();
}

void MainWindow::start(const tf_handlers &newHandlers)
{
	handlers = newHandlers;
	selectScene(0);
	api->on_event(OBS_FRONTEND_EVENT_FINISHED_LOADING);
}

void MainWindow::closePlugins()
{
	handlers = {};
	api->close();
}

void MainWindow::selectScene(int index)
{
	if (!handlers.select_scene) {
		return;
	}
	api->setScene(handlers.select_scene(handlers.user, index));
	panel->rootObject()->setProperty("currentScene", index);
}
