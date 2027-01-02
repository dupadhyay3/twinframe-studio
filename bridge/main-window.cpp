#include "main-window.hpp"

#include <QCloseEvent>
#include <QColorDialog>
#include <QCoreApplication>
#include <QDockWidget>
#include <QFileDialog>
#include <QFileInfo>
#include <QFontDialog>
#include <QJsonArray>
#include <QJsonDocument>
#include <QLayout>
#include <QMenuBar>
#include <QMessageBox>
#include <QQmlError>
#include <QQuickItem>
#include <QScreen>
#include <QTimer>
#include <QWheelEvent>
#include <QWindow>

#include <cmath>
#include <utility>

namespace {

constexpr QSize usualSize(1280, 720);
// The least room for the interface.
constexpr QSize fullMinimum(800, 560);
constexpr QSize compactMinimum(480, 400);
constexpr double zoomStep = 1.25;

QString toText(const QJsonObject &command)
{
	return QString::fromUtf8(QJsonDocument(command).toJson(QJsonDocument::Compact));
}

// The rows are described in ui/Menus.qml.
void addRows(QMenu *menu, const QJsonArray &rows)
{
	for (const QJsonValue &row : rows) {
		if (row.isNull()) {
			menu->addSeparator();
			continue;
		}
		const QString text =
			row[QLatin1String("text")].toString().replace(QLatin1Char('&'), QLatin1String("&&"));
		if (row[QLatin1String("rows")].isArray()) {
			addRows(menu->addMenu(text), row[QLatin1String("rows")].toArray());
			continue;
		}
		QAction *action = menu->addAction(text);
		action->setData(row[QLatin1String("number")].toInt());
		action->setEnabled(row[QLatin1String("enabled")].toBool(true));
		if (row[QLatin1String("checked")].isBool()) {
			action->setCheckable(true);
			action->setChecked(row[QLatin1String("checked")].toBool());
		}
	}
}

} // namespace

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
	} else if (event->button() == Qt::MiddleButton) {
		panStart = event->position();
	} else if (event->button() == Qt::RightButton) {
		// Selects what is there.
		sendMouse(Press, event);
		sendMouse(Release, event);
		emit menuRequested();
	}
}

void Preview::mouseMoveEvent(QMouseEvent *event)
{
	if (event->buttons().testFlag(Qt::LeftButton)) {
		sendMouse(Move, event);
	} else if (event->buttons().testFlag(Qt::MiddleButton)) {
		pan(event->position() - panStart);
		panStart = event->position();
	}
}

void Preview::mouseReleaseEvent(QMouseEvent *event)
{
	if (event->button() == Qt::LeftButton) {
		sendMouse(Release, event);
	}
}

void Preview::zoom(double by, QPointF at)
{
	const QPointF pixels = at * devicePixelRatioF();
	emit zoomed({{QStringLiteral("do"), QStringLiteral("zoomPreview")},
		     {QStringLiteral("by"), by},
		     {QStringLiteral("at"), QJsonArray{pixels.x(), pixels.y()}}});
}

void Preview::pan(QPointF by)
{
	const QPointF pixels = by * devicePixelRatioF();
	emit zoomed({{QStringLiteral("do"), QStringLiteral("movePreview")},
		     {QStringLiteral("by"), QJsonArray{pixels.x(), pixels.y()}}});
}

// With Ctrl or Command it zooms, otherwise it moves what is zoomed.
void Preview::wheelEvent(QWheelEvent *event)
{
	if (event->modifiers().testFlag(Qt::ControlModifier)) {
		// 120 is one step of a wheel.
		zoom(std::pow(zoomStep, event->angleDelta().y() / 120.0), event->position());
	} else {
		pan(event->pixelDelta().isNull() ? event->angleDelta() / 2 : event->pixelDelta());
	}
	event->accept();
}

// Two fingers on the trackpad of a Mac.
bool Preview::event(QEvent *event)
{
	if (event->type() == QEvent::NativeGesture) {
		auto *gesture = static_cast<QNativeGestureEvent *>(event);
		if (gesture->gestureType() == Qt::ZoomNativeGesture) {
			zoom(1.0 + gesture->value(), gesture->position());
			return true;
		}
	}
	return QWidget::event(event);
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

MainWindow::MainWindow(const QString &qmlPath, bool safeMode, const char *pluginFolder, const char *profile)
	: panel(new QQuickWidget)
{
	setWindowTitle(QStringLiteral("TwinFrame Studio"));
	resize(usualSize);

	auto *centre = new QWidget(this);
	centre->setMinimumSize(fullMinimum);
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
		connect(previews[layout], &Preview::zoomed, this, [this, layout](QJsonObject change) {
			change[QLatin1String("layout")] = layout == 0 ? QStringLiteral("horizontal")
								      : QStringLiteral("vertical");
			command(toText(change));
		});
		connect(previews[layout], &Preview::menuRequested, this,
			[this] { QMetaObject::invokeMethod(backend, "openPreviewMenu"); });
	}

	QMenu *file = menuBar()->addMenu(tr("File"));
	file->addAction(tr("Save a Screenshot"), QKeySequence(QStringLiteral("Ctrl+Shift+S")), this,
			[this] { command(QStringLiteral(R"({"do":"takeScreenshot"})")); });
	file->addSeparator();
	file->addAction(tr("Quit"), QKeySequence(QStringLiteral("Ctrl+Q")), this, &QWidget::close);
	QMenu *edit = menuBar()->addMenu(tr("Edit"));
	edit->addAction(tr("Undo"), QKeySequence::Undo, this, [this] { command(QStringLiteral(R"({"do":"undo"})")); });
	edit->addAction(tr("Redo"), QKeySequence::Redo, this, [this] { command(QStringLiteral(R"({"do":"redo"})")); });
	edit->addSeparator();
	// Text fields take these keys first.
	edit->addAction(tr("Copy the Source"), QKeySequence::Copy, this,
			[this] { command(QStringLiteral(R"({"do":"copySelected"})")); });
	edit->addAction(tr("Paste the Source"), QKeySequence::Paste, this,
			[this] { command(QStringLiteral(R"({"do":"pasteItem","separate":false})")); });
	edit->addAction(tr("Paste as a Separate Copy"), QKeySequence(QStringLiteral("Ctrl+Shift+V")), this,
			[this] { command(QStringLiteral(R"({"do":"pasteItem","separate":true})")); });
	edit->addSeparator();
	edit->addAction(tr("Find a Command, Scene or Source"), QKeySequence(QStringLiteral("Ctrl+K")), this,
			[this] { QMetaObject::invokeMethod(backend, "openPage", Q_ARG(QString, "palette")); });
	QMenu *view = menuBar()->addMenu(tr("View"));
	compactAction = view->addAction(tr("Compact View"), QKeySequence(QStringLiteral("Ctrl+Shift+M")), this,
					[this](bool on) {
						command(on ? QStringLiteral(R"({"do":"setCompact","on":true})")
							   : QStringLiteral(R"({"do":"setCompact","on":false})"));
					});
	compactAction->setCheckable(true);
	// On the QWindow, because setWindowFlag would replace the windows that
	// libobs draws in.
	view->addAction(tr("Always on Top"), this, [this](bool on) {
		    windowHandle()->setFlag(Qt::WindowStaysOnTopHint, on);
	    })->setCheckable(true);
	view->addSeparator();
	const auto zoom = [this](double by) {
		return [this, by] {
			command(toText(
				{{QStringLiteral("do"), QStringLiteral("zoomPreview")}, {QStringLiteral("by"), by}}));
		};
	};
	view->addAction(tr("Zoom In"), QKeySequence(QStringLiteral("Ctrl+=")), this, zoom(zoomStep));
	view->addAction(tr("Zoom Out"), QKeySequence(QStringLiteral("Ctrl+-")), this, zoom(1 / zoomStep));
	view->addAction(tr("Whole Picture"), QKeySequence(QStringLiteral("Ctrl+0")), this, zoom(0));
	QAction *lock = view->addAction(tr("Lock the Previews"), this, [this](bool on) {
		command(toText({{QStringLiteral("do"), QStringLiteral("lockPreviews")}, {QStringLiteral("on"), on}}));
	});
	lock->setCheckable(true);
	connect(view, &QMenu::aboutToShow, lock,
		[this, lock] { lock->setChecked(backend->property("previewsLocked").toBool()); });
	view->addSeparator();
	addLayoutMenu(view->addMenu(tr("Show Horizontal")), 0);
	addLayoutMenu(view->addMenu(tr("Show Vertical")), 1);
	view->addSeparator();
	view->addAction(tr("Reset the Layout"), this, &MainWindow::resetLayout);
	QMenu *docks = menuBar()->addMenu(tr("Docks"));
	docks->addAction(tr("Chat and Web Pages"), this,
			 [this] { QMetaObject::invokeMethod(backend, "openPage", Q_ARG(QString, "pages")); });
	docks->addSeparator();
	pages = std::make_unique<WebDocks>(this, docks);
	QMenu *tools = menuBar()->addMenu(tr("Tools"));
	const QByteArray texts = QFileInfo(qmlPath).dir().filePath(QStringLiteral("obs-texts.ini")).toUtf8();
	// Plugins call from their own threads too. Then the command waits for this
	// one. The plugin does not, or both could wait for each other.
	api = new FrontendApi(this, docks, tools, safeMode, pluginFolder, profile, texts.constData(),
			      [this](const QByteArray &json) {
				      QMetaObject::invokeMethod(this, "command", Qt::AutoConnection,
								Q_ARG(QString, QString::fromUtf8(json)));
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
		connect(backend, SIGNAL(menuRequested(QString)), this, SLOT(showMenu(QString)), Qt::QueuedConnection);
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
	isStarted = true;
	for (const QString &json : std::exchange(early, {})) {
		command(json);
	}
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
	// Before the docks are gone.
	const QByteArray state = compactAction->isChecked() ? fullPlace : place();
	command(QStringLiteral(R"({"do":"saveWindow","state":"%1"})").arg(QString::fromLatin1(state)));
	handlers = {};
	// They use libobs, which ends before this window.
	for (LiveWindow *live : {layoutWindows[0].data(), layoutWindows[1].data(), interaction.data()}) {
		delete live;
	}
	pages->close();
	api->close();
}

// The window and its docks, as text.
QByteArray MainWindow::place() const
{
	return saveGeometry().toBase64() + ' ' + saveState().toBase64();
}

void MainWindow::setPlace(const QByteArray &place)
{
	const QList<QByteArray> parts = place.split(' ');
	if (parts.size() == 2) {
		restoreGeometry(QByteArray::fromBase64(parts[0]));
		restoreState(QByteArray::fromBase64(parts[1]));
	}
}

void MainWindow::restore(const QByteArray &state)
{
	usualPlace = saveState();
	setPlace(state);
}

void MainWindow::resetLayout()
{
	command(QStringLiteral(R"({"do":"setCompact","on":false})"));
	command(QStringLiteral(R"({"do":"setPanels"})"));
	setWindowState(windowState() & ~(Qt::WindowMaximized | Qt::WindowFullScreen));
	resize(usualSize);
	restoreState(usualPlace);
}

void MainWindow::addLayoutMenu(QMenu *menu, int layout)
{
	// Screens can come and go.
	connect(menu, &QMenu::aboutToShow, this, [this, menu, layout] {
		menu->clear();
		const QList<QScreen *> screens = QGuiApplication::screens();
		for (int i = 0; i < screens.size(); i++) {
			const QSize size = screens[i]->size() * screens[i]->devicePixelRatio();
			const QString text = tr("On All of Screen %1 (%2 x %3)");
			menu->addAction(text.arg(i + 1).arg(size.width()).arg(size.height()), this,
					[this, layout, screen = QPointer(screens[i])] { showLayout(layout, screen); });
		}
		menu->addAction(tr("In a Window"), this, [this, layout] { showLayout(layout, nullptr); });
		QAction *close =
			menu->addAction(tr("Close (Esc)"), this, [this, layout] { delete layoutWindows[layout]; });
		close->setEnabled(!layoutWindows[layout].isNull());
	});
}

void MainWindow::showLayout(int layout, QScreen *screen)
{
	const OBSCanvas canvas = api->canvas(layout);
	if (!canvas) {
		return;
	}
	delete layoutWindows[layout];
	auto *live = new LiveWindow(layout == 0 ? tr("Horizontal") : tr("Vertical"), canvas);
	layoutWindows[layout] = live;
	if (screen) {
		live->setGeometry(screen->geometry());
		live->setCursor(Qt::BlankCursor);
		live->showFullScreen();
	} else {
		live->show();
	}
}

void MainWindow::interact(obs_source_t *source)
{
	if (obs_source_get_output_flags(source) & OBS_SOURCE_INTERACTION) {
		delete interaction;
		interaction = new LiveWindow(this, source);
		interaction->show();
	}
}

void MainWindow::setCompact(bool on)
{
	compactAction->setChecked(on);
	centralWidget()->setMinimumSize(on ? compactMinimum : fullMinimum);
	if (!on) {
		setPlace(fullPlace);
		return;
	}
	fullPlace = place();
	for (QDockWidget *dock : findChildren<QDockWidget *>()) {
		if (!dock->isFloating()) {
			dock->hide();
		}
	}
	setWindowState(windowState() & ~(Qt::WindowMaximized | Qt::WindowFullScreen));
	// Otherwise the earlier minimum still counts.
	layout()->activate();
	resize(compactMinimum);
}

void MainWindow::command(const QString &json)
{
	if (handlers.command) {
		handlers.command(handlers.user, json.toUtf8().constData());
	} else if (!isStarted) {
		early.append(json);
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
		if (!shown && preview->hasFocus()) {
			// Otherwise Qt moves on to the first button, and Enter presses it.
			panel->setFocus(Qt::OtherFocusReason);
		}
		preview->setVisible(shown);
		preview->raise();
		if (!shown) {
			// Qt can miss this when the preview was only there for a moment.
			QTimer::singleShot(0, panel, qOverload<>(&QWidget::update));
		}
		if (handlers.preview_shown) {
			handlers.preview_shown(handlers.user, layout, shown);
		}
	}
}

void MainWindow::showMenu(const QString &json)
{
	QMenu menu(this);
	addRows(&menu, QJsonDocument::fromJson(json.toUtf8()).array());
	const QAction *chosen = menu.exec(QCursor::pos());
	const QVariant number = chosen ? chosen->data() : QVariant(0);
	QMetaObject::invokeMethod(backend, "finishPick", Q_ARG(QVariant, number));
}

void MainWindow::pick(const QString &mode, const QString &filter, const QString &current)
{
	QVariant picked;
	if (mode == QLatin1String("open")) {
		picked = QFileDialog::getOpenFileName(this, QString(), current, filter);
	} else if (mode == QLatin1String("save")) {
		QFileDialog dialog(this, QString(), current, filter);
		dialog.setAcceptMode(QFileDialog::AcceptSave);
		// Only some systems add it when the user leaves it out.
		dialog.setDefaultSuffix(QFileInfo(current).suffix());
		dialog.selectFile(current);
		if (dialog.exec() == QDialog::Accepted) {
			picked = dialog.selectedFiles().value(0);
		}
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
	QMetaObject::invokeMethod(backend, "finishPick", Q_ARG(QVariant, picked));
}
