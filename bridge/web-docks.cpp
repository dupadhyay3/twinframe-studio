#include "web-docks.hpp"

#include <browser-panel.hpp>

#include <QCloseEvent>
#include <QElapsedTimer>
#include <QEventLoop>
#include <QLabel>
#include <QTimer>

#include <set>
#include <utility>
#include <vector>

WebDock::WebDock(QMainWindow *window, QCef *browser, const tf_page &page)
	: QDockWidget(QString::fromUtf8(page.name), window)
{
	setObjectName(QStringLiteral("web-page-%1").arg(page.id));
	setAttribute(Qt::WA_NativeWindow);
	setMinimumSize(200, 120);
	if (browser) {
		view = browser->create_widget(this, page.address);
	}
	if (!view) {
		auto *label = new QLabel(QStringLiteral("This version of the app cannot show web pages."));
		label->setWordWrap(true);
		label->setAlignment(Qt::AlignCenter);
		setWidget(label);
		return;
	}
	// For windows to sign in.
	view->allowAllPopups(true);
	view->installEventFilter(this);
	setWidget(view);
}

WebDock::~WebDock()
{
	closePage();
}

bool WebDock::eventFilter(QObject *object, QEvent *event)
{
	if (object == view && event->type() == QEvent::Show) {
		isStarted = true;
	}
	return QDockWidget::eventFilter(object, event);
}

// Chromium starts a page later, with tasks that use the view without checking
// that it still exists. Returns whether they are done.
bool WebDock::waitForPage()
{
	// Setting the normal zoom only works once the page is there.
	const auto isThere = [this] {
		return view->zoomPage(0);
	};
	QElapsedTimer time;
	time.start();
	while (!isThere()) {
		if (time.hasExpired(10000)) {
			return false;
		}
		QEventLoop loop;
		QTimer::singleShot(20, &loop, &QEventLoop::quit);
		loop.exec(QEventLoop::ExcludeUserInputEvents);
	}
	return true;
}

void WebDock::closePage()
{
	if (!view || !std::exchange(isStarted, false)) {
		return;
	}
	if (waitForPage()) {
		view->closeBrowser();
		return;
	}
	blog(LOG_WARNING, "[app] A web page did not start in time.");
	// The view stays in memory, because Chromium can still use it.
	view->removeEventFilter(this);
	view->hide();
	view->setParent(nullptr);
	view = nullptr;
}

void WebDock::closeEvent(QCloseEvent *event)
{
	QDockWidget::closeEvent(event);
	if (event->isAccepted()) {
		closePage();
	}
}

// Both are here, where the type of `browser` is complete.
WebDocks::WebDocks(QMainWindow *window, QMenu *menu) : window(window), menu(menu) {}

WebDocks::~WebDocks() = default;

bool WebDocks::isAvailable()
{
	// Version 2 added closeBrowser.
	return obs_browser_qcef_version() >= 2;
}

void WebDocks::setPages(const tf_page *pages, size_t count)
{
	std::set<uint32_t> wanted;
	for (size_t i = 0; i < count; i++) {
		wanted.insert(pages[i].id);
	}
	// Closing a page lets other events in, which can call this again.
	std::vector<std::unique_ptr<WebDock>> removed;
	for (auto dock = docks.begin(); dock != docks.end();) {
		if (wanted.count(dock->first)) {
			++dock;
			continue;
		}
		removed.push_back(std::move(dock->second));
		dock = docks.erase(dock);
	}
	removed.clear();
	if (count > 0 && !browser && isAvailable()) {
		browser.reset(obs_browser_init_panel());
	}
	for (size_t i = 0; i < count; i++) {
		std::unique_ptr<WebDock> &dock = docks[pages[i].id];
		if (!dock) {
			dock = std::make_unique<WebDock>(window, browser.get(), pages[i]);
			window->addDockWidget(Qt::RightDockWidgetArea, dock.get());
			menu->addAction(dock->toggleViewAction());
		}
	}
}

void WebDocks::close()
{
	std::exchange(docks, {}).clear();
	browser.reset();
}
