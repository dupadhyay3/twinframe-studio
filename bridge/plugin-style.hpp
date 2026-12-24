#pragma once

#include <QProxyStyle>

// Buttons of plugins have no text or icon, but the name of an icon that the
// theme of OBS sets, such as "icon-plus". This style draws those.
class PluginStyle : public QProxyStyle {
public:
	PluginStyle() : QProxyStyle(QStringLiteral("Fusion")) {}

	using QProxyStyle::polish;
	void polish(QWidget *widget) override;
};
