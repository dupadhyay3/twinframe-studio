#pragma once

#include <obs.hpp>

#include <QWidget>

// A window that shows a canvas, or one source that the user can click in.
class LiveWindow : public QWidget {
	Q_OBJECT

public:
	// The window deletes itself when it is closed.
	LiveWindow(const QString &title, obs_canvas_t *canvas);
	LiveWindow(QWidget *owner, obs_source_t *source);
	~LiveWindow() override;

protected:
	QPaintEngine *paintEngine() const override { return nullptr; }
	bool event(QEvent *event) override;
	void resizeEvent(QResizeEvent *event) override;
	void timerEvent(QTimerEvent *event) override;

private:
	void prepare();
	QSize pictureSize() const;
	QRect picturePlace(QSize pixels) const;
	// Runs on the graphics thread.
	static void draw(void *window, uint32_t width, uint32_t height);
	bool sendToSource(QEvent *event);
	// The place in the source. Returns whether it is inside.
	bool locate(QPointF position, obs_mouse_event &event) const;

	const OBSCanvas canvas;
	const OBSWeakSourceAutoRelease source;
	obs_display_t *display = nullptr;
};
