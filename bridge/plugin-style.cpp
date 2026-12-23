#include "plugin-style.hpp"

#include <QAbstractButton>
#include <QApplication>
#include <QIconEngine>
#include <QPainter>
#include <QPainterPath>
#include <QPalette>

#include <algorithm>
#include <initializer_list>
#include <utility>

namespace {

// Lines on a grid of 24 by 24, as in Icon.qml.
QPainterPath shape(const QString &name)
{
	QPainterPath path;
	const auto line = [&path](std::initializer_list<QPointF> points) {
		path.moveTo(*points.begin());
		for (const QPointF &point : points) {
			path.lineTo(point);
		}
	};
	const auto is = [&name](std::initializer_list<const char *> names) {
		return std::any_of(names.begin(), names.end(),
				   [&name](const char *other) { return name == QLatin1String(other); });
	};
	if (is({"plus"})) {
		line({{12, 5}, {12, 19}});
		line({{5, 12}, {19, 12}});
	} else if (is({"minus"})) {
		line({{5, 12}, {19, 12}});
	} else if (is({"trash"})) {
		line({{5, 7}, {19, 7}});
		line({{9, 7}, {9, 4}, {15, 4}, {15, 7}});
		line({{7, 7}, {8, 20}, {16, 20}, {17, 7}});
	} else if (is({"clear", "close"})) {
		line({{6, 6}, {18, 18}});
		line({{18, 6}, {6, 18}});
	} else if (is({"up"})) {
		line({{6, 15}, {12, 9}, {18, 15}});
	} else if (is({"down"})) {
		line({{6, 9}, {12, 15}, {18, 9}});
	} else if (is({"gear", "cogs"})) {
		path.addEllipse(QPointF(12, 12), 3, 3);
		path.addEllipse(QPointF(12, 12), 6.5, 6.5);
		line({{12, 3}, {12, 5.5}});
		line({{12, 18.5}, {12, 21}});
		line({{3, 12}, {5.5, 12}});
		line({{18.5, 12}, {21, 12}});
	} else if (is({"dots-vert"})) {
		for (const int y : {6, 12, 18}) {
			path.addEllipse(QPointF(12, y), 1, 1);
		}
	} else if (is({"refresh", "media-restart"})) {
		path.arcMoveTo(5, 5, 14, 14, 40);
		path.arcTo(5, 5, 14, 14, 40, 290);
		line({{18, 3}, {18, 8}, {13, 8}});
	} else if (is({"revert"})) {
		line({{9, 5}, {5, 9}, {9, 13}});
		line({{5, 9}, {15, 9}, {19, 13}, {15, 18}, {9, 18}});
	} else if (is({"save"})) {
		line({{12, 4}, {12, 15}});
		line({{8, 11}, {12, 15}, {16, 11}});
		line({{5, 19}, {19, 19}});
	} else if (is({"filter"})) {
		line({{5, 7}, {19, 7}});
		line({{8, 12}, {16, 12}});
		line({{10, 17}, {14, 17}});
	} else if (is({"touch"})) {
		line({{7, 4}, {7, 18}, {11, 14}, {17, 14}, {7, 4}});
	} else if (is({"media-play"})) {
		line({{8, 5}, {18, 12}, {8, 19}, {8, 5}});
	} else if (is({"pause", "media-pause"})) {
		line({{9, 6}, {9, 18}});
		line({{15, 6}, {15, 18}});
	} else if (is({"media-stop"})) {
		path.addRect(7, 7, 10, 10);
	} else if (is({"media-next"})) {
		line({{7, 6}, {15, 12}, {7, 18}, {7, 6}});
		line({{18, 6}, {18, 18}});
	} else if (is({"media-prev"})) {
		line({{17, 6}, {9, 12}, {17, 18}, {17, 6}});
		line({{6, 6}, {6, 18}});
	}
	return path;
}

class LineIcon : public QIconEngine {
public:
	explicit LineIcon(QPainterPath path) : path(std::move(path)) {}

	void paint(QPainter *painter, const QRect &rect, QIcon::Mode mode, QIcon::State) override
	{
		const auto group = mode == QIcon::Disabled ? QPalette::Disabled : QPalette::Active;
		const qreal scale = qMin(rect.width(), rect.height()) / 24.0;
		painter->save();
		painter->setRenderHint(QPainter::Antialiasing);
		painter->translate(rect.center() + QPointF(0.5, 0.5) - QPointF(12, 12) * scale);
		painter->scale(scale, scale);
		// At the time of drawing, so that it follows the theme.
		painter->setPen(QPen(QApplication::palette().color(group, QPalette::ButtonText), 2, Qt::SolidLine,
				     Qt::RoundCap, Qt::RoundJoin));
		painter->drawPath(path);
		painter->restore();
	}

	// Without this, Qt fills the background with black.
	QPixmap pixmap(const QSize &size, QIcon::Mode mode, QIcon::State state) override
	{
		QPixmap pixmap(size);
		pixmap.fill(Qt::transparent);
		QPainter painter(&pixmap);
		paint(&painter, QRect(QPoint(), size), mode, state);
		return pixmap;
	}

	QIconEngine *clone() const override { return new LineIcon(*this); }

private:
	QPainterPath path;
};

} // namespace

void PluginStyle::polish(QWidget *widget)
{
	QProxyStyle::polish(widget);
	auto *button = qobject_cast<QAbstractButton *>(widget);
	if (!button || !button->icon().isNull()) {
		return;
	}
	const QStringList classes = button->property("class").toString().split(QLatin1Char(' '), Qt::SkipEmptyParts);
	for (const QString &name : classes) {
		if (name.startsWith(QLatin1String("icon-"))) {
			const QPainterPath path = shape(name.mid(5));
			if (!path.isEmpty()) {
				button->setIcon(QIcon(new LineIcon(path)));
			}
		}
	}
}
