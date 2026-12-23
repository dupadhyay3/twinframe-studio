#pragma once

#include "bridge.h"
#include "frontend-api.hpp"

#include <QMainWindow>
#include <QQuickWidget>

// A native child window that libobs draws in. Qt must not paint over it.
class Preview : public QWidget {
	Q_OBJECT

public:
	explicit Preview(QWidget *parent);

	QSize pixelSize() const { return size() * devicePixelRatioF(); }

signals:
	void resized(QSize pixels);

protected:
	QPaintEngine *paintEngine() const override { return nullptr; }
	void resizeEvent(QResizeEvent *event) override;
};

// A Qt Widgets main window, so that plugin docks attach as in OBS (PLG-10),
// around a Qt Quick panel.
class MainWindow : public QMainWindow {
	Q_OBJECT

public:
	explicit MainWindow(const QString &qmlPath);
	~MainWindow() override;

	bool qmlLoaded() const { return panel->status() == QQuickWidget::Ready; }
	void start(const tf_handlers &handlers);
	void closePlugins();

	Preview *preview;
	FrontendApi *api;

public slots:
	// Called from QML.
	void selectScene(int index);

protected:
	void closeEvent(QCloseEvent *event) override;

private:
	QQuickWidget *panel;
	tf_handlers handlers = {};
};
