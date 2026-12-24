#pragma once

#include "bridge.h"

#include <QDockWidget>
#include <QMainWindow>
#include <QMenu>

#include <map>
#include <memory>

struct QCef;
class QCefWidget;

// A web page beside the scenes. The page ends when the user closes the dock, and
// loads again when it opens.
class WebDock : public QDockWidget {
public:
	WebDock(QMainWindow *window, QCef *browser, const tf_page &page);
	~WebDock() override;

protected:
	void closeEvent(QCloseEvent *event) override;

private:
	QCefWidget *view = nullptr;
};

// The docks with web pages. They use the Chromium of the obs-browser module.
class WebDocks {
public:
	WebDocks(QMainWindow *window, QMenu *menu);
	~WebDocks();

	static bool isAvailable();
	// Adds and removes docks until there is one for each page.
	void setPages(const tf_page *pages, size_t count);
	// Must run before libobs unloads the module.
	void close();

private:
	QMainWindow *window;
	QMenu *menu;
	std::unique_ptr<QCef> browser;
	std::map<uint32_t, std::unique_ptr<WebDock>> docks;
};
