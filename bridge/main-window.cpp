#include "main-window.hpp"

#include <QCloseEvent>
#include <QColorDialog>
#include <QCoreApplication>
#include <QFileDialog>
#include <QFontDialog>
#include <QMenuBar>
#include <QMessageBox>
#include <QQmlError>
#include <QQuickItem>
#include <QTimer>

Preview::Preview(QWidget *parent) : QWidget(parent)
{
	setAttribute(Qt::WA_NativeWindow);
	setAttribute(Qt::WA_DontCreateNativeAncestors);
	setAttribute(Qt::WA_PaintOnScreen);
	setAttribute(Qt::WA_StaticContents);
	setAttribute(Qt::WA_NoSystemBackground);
	setAttribute(Qt::WA_OpaquePaintEvent);
	setFocusPolicy(Qt::StrongFocus);
	hide();
}

void Preview::resizeEvent(QResizeEvent *event)
{
	QWidget::resizeEvent(event);
	emit resized(pixelSize());
}

void Preview::sendMouse(Action action, const QMouseEvent *event)
{
	const bool snap = !event->modifiers().testFlag(Qt::ControlModifier);
	emit mouse(action, event->position() * devicePixelRatioF(), snap);
}

void Preview::mousePressEvent(QMouseEvent *event)
{
	if (event->button() == Qt::LeftButton) {
		sendMouse(Press, event);
	}
}

void Preview::mouseMoveEvent(QMouseEvent *event)
{
	if (event->buttons().testFlag(Qt::LeftButton)) {
		sendMouse(Move, event);
	}
}

void Preview::mouseReleaseEvent(QMouseEvent *event)
{
	if (event->button() == Qt::LeftButton) {
		sendMouse(Release, event);
	}
}

void Preview::keyPressEvent(QKeyEvent *event)
{
	const int step = event->modifiers().testFlag(Qt::ShiftModifier) ? 10 : 1;
	int dx = 0;
	int dy = 0;
	switch (event->key()) {
	case Qt::Key_Left:
		dx = -step;
		break;
	case Qt::Key_Right:
		dx = step;
		break;
	case Qt::Key_Up:
		dy = -step;
		break;
	case Qt::Key_Down:
		dy = step;
		break;
	case Qt::Key_Delete:
	case Qt::Key_Backspace:
		emit command(QStringLiteral(R"({"do":"removeSelected"})"));
		return;
	default:
		QWidget::keyPressEvent(event);
		return;
	}
	emit command(QStringLiteral(R"({"do":"nudge","dx":%1,"dy":%2})").arg(dx).arg(dy));
}

MainWindow::MainWindow(const QString &qmlPath, bool safeMode) : panel(new QQuickWidget)
{
	setWindowTitle(QStringLiteral("TwinFrame Studio"));
	resize(1280, 720);

	auto *centre = new QWidget(this);
	centre->setMinimumSize(800, 560);
	centre->installEventFilter(this);
	panel->setParent(centre);
	panel->setResizeMode(QQuickWidget::SizeRootObjectToView);
	setCentralWidget(centre);
	for (int layout = 0; layout < 2; layout++) {
		previews[layout] = new Preview(centre);
		connect(previews[layout], &Preview::command, this, &MainWindow::command);
		connect(previews[layout], &Preview::resized, this, [this, layout](QSize pixels) {
			if (handlers.preview_resized) {
				handlers.preview_resized(handlers.user, layout, pixels.width(), pixels.height());
			}
		});
		connect(previews[layout], &Preview::mouse, this, [this, layout](int action, QPointF pixels, bool snap) {
			if (handlers.preview_mouse) {
				handlers.preview_mouse(handlers.user, layout, action, float(pixels.x()),
						       float(pixels.y()), snap);
			}
		});
	}

	QMenu *file = menuBar()->addMenu(tr("File"));
	file->addAction(tr("Quit"), QKeySequence(QStringLiteral("Ctrl+Q")), this, &QWidget::close);
	QMenu *edit = menuBar()->addMenu(tr("Edit"));
	edit->addAction(tr("Undo"), QKeySequence::Undo, this, [this] { command(QStringLiteral(R"({"do":"undo"})")); });
	edit->addAction(tr("Redo"), QKeySequence::Redo, this, [this] { command(QStringLiteral(R"({"do":"redo"})")); });
	edit->addSeparator();
	edit->addAction(tr("Find a Command, Scene or Source"), QKeySequence(QStringLiteral("Ctrl+K")), this,
			[this] { QMetaObject::invokeMethod(backend, "openPalette"); });
	QMenu *docks = menuBar()->addMenu(tr("Docks"));
	QMenu *tools = menuBar()->addMenu(tr("Tools"));
	// Plugins call from their own threads too. Then the command waits for this
	// one. The plugin does not, or both could wait for each other.
	api = new FrontendApi(this, docks, tools, safeMode, [this](const QByteArray &json) {
		QMetaObject::invokeMethod(this, "command", Qt::AutoConnection, Q_ARG(QString, QString::fromUtf8(json)));
	});
	// The API library takes ownership of the callbacks.
	obs_frontend_set_callbacks_internal(api);

	panel->setSource(QUrl::fromLocalFile(qmlPath));
	for (const QQmlError &error : panel->errors()) {
		blog(LOG_ERROR, "%s", error.toString().toUtf8().constData());
	}
	if (QQuickItem *root = panel->rootObject()) {
		backend = root->property("backend").value<QObject *>();
	}
	if (backend) {
		connect(backend, SIGNAL(command(QString)), this, SLOT(command(QString)));
		connect(backend, SIGNAL(previewPlaced(int, double, double, double, double, bool)), this,
			SLOT(placePreview(int, double, double, double, double, bool)));
		// Queued, because a dialog runs its own event loop.
		connect(backend, SIGNAL(pickRequested(QString, QString, QString)), this,
			SLOT(pick(QString, QString, QString)), Qt::QueuedConnection);
	}
}

MainWindow::~MainWindow()
{
	obs_frontend_set_callbacks_internal(nullptr);
}

bool MainWindow::eventFilter(QObject *object, QEvent *event)
{
	if (event->type() == QEvent::Resize) {
		panel->setGeometry(static_cast<QWidget *>(object)->rect());
	}
	return QMainWindow::eventFilter(object, event);
}

void MainWindow::closeEvent(QCloseEvent *event)
{
	// Closing would destroy the preview windows while libobs still draws in
	// them. Leave the event loop instead; tf_window_destroy removes the window.
	event->ignore();
	if (closing) {
		return;
	}
	if (api->isBusy()) {
		closing = true;
		const auto answer = QMessageBox::question(this, tr("Close TwinFrame Studio?"),
							  tr("This ends your stream and recording."),
							  QMessageBox::Close | QMessageBox::Cancel,
							  QMessageBox::Cancel);
		closing = false;
		if (answer != QMessageBox::Close) {
			return;
		}
	}
	QCoreApplication::quit();
}

void MainWindow::start(const tf_handlers &newHandlers)
{
	handlers = newHandlers;
	QMetaObject::invokeMethod(backend, "start");
	api->on_event(OBS_FRONTEND_EVENT_FINISHED_LOADING);

	auto *timer = new QTimer(this);
	connect(timer, &QTimer::timeout, this, [this] {
		if (handlers.tick) {
			handlers.tick(handlers.user);
		}
	});
	timer->start(33);
}

void MainWindow::closePlugins()
{
	handlers = {};
	api->close();
}

void MainWindow::command(const QString &json)
{
	if (handlers.command) {
		handlers.command(handlers.user, json.toUtf8().constData());
	}
}

void MainWindow::update(const QString &json)
{
	QMetaObject::invokeMethod(backend, "receive", Q_ARG(QString, json));
}

void MainWindow::updateLevels(const QString &json)
{
	QMetaObject::invokeMethod(backend, "receiveLevels", Q_ARG(QString, json));
}

void MainWindow::placePreview(int layout, double x, double y, double width, double height, bool shown)
{
	Preview *preview = previews[layout];
	if (shown) {
		preview->setGeometry(QRectF(x, y, width, height).toAlignedRect());
	}
	if (preview->isHidden() == shown) {
		preview->setVisible(shown);
		preview->raise();
		if (handlers.preview_shown) {
			handlers.preview_shown(handlers.user, layout, shown);
		}
	}
}

void MainWindow::pick(const QString &mode, const QString &filter, const QString &current)
{
	QVariant picked;
	if (mode == QLatin1String("open")) {
		picked = QFileDialog::getOpenFileName(this, QString(), current, filter);
	} else if (mode == QLatin1String("save")) {
		picked = QFileDialog::getSaveFileName(this, QString(), current, filter);
	} else if (mode == QLatin1String("folder")) {
		picked = QFileDialog::getExistingDirectory(this, QString(), current);
	} else if (mode == QLatin1String("colour")) {
		const QColor colour =
			QColorDialog::getColor(QColor(current), this, QString(), QColorDialog::ShowAlphaChannel);
		picked = colour.isValid() ? colour.name(QColor::HexArgb) : QString();
	} else if (mode == QLatin1String("font")) {
		QFont font(current, 72);
		bool accepted = false;
		font = QFontDialog::getFont(&accepted, font, this);
		if (accepted) {
			picked = QVariantMap{{QStringLiteral("face"), font.family()},
					     {QStringLiteral("size"), font.pointSize()},
					     {QStringLiteral("style"), font.styleName()},
					     {QStringLiteral("bold"), font.bold()},
					     {QStringLiteral("italic"), font.italic()}};
		}
	}
	QMetaObject::invokeMethod(backend, "picked", Q_ARG(QVariant, picked));
}
