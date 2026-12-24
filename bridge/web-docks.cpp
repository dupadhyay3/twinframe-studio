#include "web-docks.hpp"

#include <browser-panel.hpp>

#include <QCloseEvent>
#include <QLabel>

#include <set>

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
	setWidget(view);
}

WebDock::~WebDock()
{
	if (view) {
		view->closeBrowser();
	}
}

void WebDock::closeEvent(QCloseEvent *event)
{
	QDockWidget::closeEvent(event);
	if (view && event->isAccepted()) {
		view->closeBrowser();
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
	std::erase_if(docks, [&](const auto &dock) { return !wanted.count(dock.first); });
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
	docks.clear();
	browser.reset();
}
