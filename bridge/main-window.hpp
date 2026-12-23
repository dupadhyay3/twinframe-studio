#pragma once

#include "bridge.h"
#include "frontend-api.hpp"
#include "live-window.hpp"
#include "web-docks.hpp"

#include <QJsonObject>
#include <QMainWindow>
#include <QPointer>
#include <QQuickWidget>

#include <memory>

// A native child window that libobs draws in. Qt must not paint over it.
class Preview : public QWidget {
	Q_OBJECT

public:
	enum Action { Press, Move, Release };

	explicit Preview(QWidget *parent);

	QSize pixelSize() const { return size() * devicePixelRatioF(); }

signals:
	void resized(QSize pixels);
	void mouse(int action, QPointF pixels, bool snap);
	// `change` is a command for this preview, without the layout.
	void zoomed(QJsonObject change);
	void menuRequested();
	void command(const QString &json);

protected:
	QPaintEngine *paintEngine() const override { return nullptr; }
	void resizeEvent(QResizeEvent *event) override;
	void mousePressEvent(QMouseEvent *event) override;
	void mouseMoveEvent(QMouseEvent *event) override;
	void mouseReleaseEvent(QMouseEvent *event) override;
	void keyPressEvent(QKeyEvent *event) override;
	void wheelEvent(QWheelEvent *event) override;
	bool event(QEvent *event) override;

private:
	void sendMouse(Action action, const QMouseEvent *event);
	void zoom(double by, QPointF at);
	void pan(QPointF by);

	QPointF panStart;
};

// A Qt Widgets main window, so that plugin docks attach as in OBS (PLG-10). The
// QML fills its centre and tells where the previews go.
class MainWindow : public QMainWindow {
	Q_OBJECT

public:
	explicit MainWindow(const QString &qmlPath, bool safeMode, const char *pluginFolder, const char *profile);
	~MainWindow() override;

	bool qmlLoaded() const { return backend != nullptr; }
	void start(const tf_handlers &handlers);
	void closePlugins();
	void update(const QString &json);
	void updateLevels(const QString &json);
	void restore(const QByteArray &state);
	void setCompact(bool on);
	void interact(obs_source_t *source);
	// Fills this screen with a layout, or shows it in a window without one.
	void showLayout(int layout, QScreen *screen);

	Preview *previews[2];
	FrontendApi *api;
	std::unique_ptr<WebDocks> pages;

public slots:
	void command(const QString &json);

protected:
	bool eventFilter(QObject *object, QEvent *event) override;
	void closeEvent(QCloseEvent *event) override;

private slots:
	// Called from QML, in QML coordinates.
	void placePreview(int layout, double x, double y, double width, double height, bool shown);
	void showMenu(const QString &json);
	void pick(const QString &mode, const QString &filter, const QString &current);

private:
	QByteArray place() const;
	void setPlace(const QByteArray &place);
	void resetLayout();
	void addLayoutMenu(QMenu *menu, int layout);

	QQuickWidget *panel;
	QPointer<LiveWindow> layoutWindows[2];
	QPointer<LiveWindow> interaction;
	QAction *compactAction;
	// The place of the window and the docks before any change, and before the
	// compact view.
	QByteArray usualPlace;
	QByteArray fullPlace;
	QObject *backend = nullptr;
	tf_handlers handlers = {};
	bool closing = false;
	bool isStarted = false;
	// What plugins asked while they loaded.
	QStringList early;
};
