#include "live-window.hpp"

#include "bridge.h"

#include <graphics/graphics.h>

#include <QKeyEvent>

namespace {

int modifiersOf(const QInputEvent *event)
{
	const Qt::KeyboardModifiers keys = event->modifiers();
	int result = INTERACT_NONE;
	if (keys.testFlag(Qt::ShiftModifier)) {
		result |= INTERACT_SHIFT_KEY;
	}
	if (keys.testFlag(Qt::AltModifier)) {
		result |= INTERACT_ALT_KEY;
	}
#if defined(__APPLE__)
	// Qt calls the Command key Control.
	if (keys.testFlag(Qt::ControlModifier)) {
		result |= INTERACT_COMMAND_KEY;
	}
	if (keys.testFlag(Qt::MetaModifier)) {
		result |= INTERACT_CONTROL_KEY;
	}
#else
	if (keys.testFlag(Qt::ControlModifier)) {
		result |= INTERACT_CONTROL_KEY;
	}
#endif
	return result;
}

int modifiersOf(const QMouseEvent *event)
{
	int result = modifiersOf(static_cast<const QInputEvent *>(event));
	if (event->buttons().testFlag(Qt::LeftButton)) {
		result |= INTERACT_MOUSE_LEFT;
	}
	if (event->buttons().testFlag(Qt::MiddleButton)) {
		result |= INTERACT_MOUSE_MIDDLE;
	}
	if (event->buttons().testFlag(Qt::RightButton)) {
		result |= INTERACT_MOUSE_RIGHT;
	}
	return result;
}

} // namespace

LiveWindow::LiveWindow(const QString &title, obs_canvas_t *canvas) : canvas(canvas)
{
	setWindowTitle(title);
	prepare();
}

LiveWindow::LiveWindow(QWidget *owner, obs_source_t *source)
	: QWidget(owner, Qt::Window),
	  source(obs_source_get_weak_source(source))
{
	setWindowTitle(QString::fromUtf8(obs_source_get_name(source)));
	setMouseTracking(true);
	setFocusPolicy(Qt::StrongFocus);
	prepare();
}

void LiveWindow::prepare()
{
	setAttribute(Qt::WA_DeleteOnClose);
	setAttribute(Qt::WA_NativeWindow);
	setAttribute(Qt::WA_PaintOnScreen);
	setAttribute(Qt::WA_NoSystemBackground);
	setAttribute(Qt::WA_OpaquePaintEvent);
	const QSize picture = pictureSize();
	resize(picture.isEmpty() ? QSize(960, 540) : picture.scaled(960, 720, Qt::KeepAspectRatio));

	const QSize pixels = size() * devicePixelRatioF();
	gs_init_data info = {};
	info.cx = pixels.width();
	info.cy = pixels.height();
	info.format = GS_BGRA;
	info.zsformat = GS_ZS_NONE;
#if defined(_WIN32)
	info.window.hwnd = reinterpret_cast<HWND>(winId());
#elif defined(__APPLE__)
	info.window.view = reinterpret_cast<decltype(info.window.view)>(winId());
#else
	info.window.id = winId();
	info.window.display = tf_native_display();
#endif
	display = obs_display_create(&info, 0xFF000000);
	obs_display_add_draw_callback(display, draw, this);
	if (const OBSSourceAutoRelease strong = obs_weak_source_get_source(source)) {
		// So that it draws although no scene shows it.
		obs_source_inc_showing(strong);
		startTimer(1000);
	}
}

LiveWindow::~LiveWindow()
{
	obs_display_remove_draw_callback(display, draw, this);
	obs_display_destroy(display);
	if (const OBSSourceAutoRelease strong = obs_weak_source_get_source(source)) {
		obs_source_send_focus(strong, false);
		obs_source_dec_showing(strong);
	}
}

QSize LiveWindow::pictureSize() const
{
	if (canvas) {
		obs_video_info info = {};
		return obs_canvas_get_video_info(canvas, &info) ? QSize(info.base_width, info.base_height) : QSize();
	}
	const OBSSourceAutoRelease strong = obs_weak_source_get_source(source);
	return strong ? QSize(obs_source_get_width(strong), obs_source_get_height(strong)) : QSize();
}

QRect LiveWindow::picturePlace(QSize pixels) const
{
	QRect place(QPoint(), pictureSize().scaled(pixels, Qt::KeepAspectRatio));
	place.moveTopLeft(QPoint((pixels.width() - place.width()) / 2, (pixels.height() - place.height()) / 2));
	return place;
}

void LiveWindow::draw(void *data, uint32_t width, uint32_t height)
{
	const auto *window = static_cast<const LiveWindow *>(data);
	const QSize picture = window->pictureSize();
	if (picture.isEmpty()) {
		return;
	}
	const QRect place = window->picturePlace(QSize(width, height));
	gs_viewport_push();
	gs_projection_push();
	gs_ortho(0.0F, float(picture.width()), 0.0F, float(picture.height()), -100.0F, 100.0F);
	gs_set_viewport(place.x(), place.y(), place.width(), place.height());
	if (window->canvas) {
		obs_render_canvas_texture(window->canvas);
	} else if (const OBSSourceAutoRelease source = obs_weak_source_get_source(window->source)) {
		const bool before = gs_set_linear_srgb(true);
		obs_source_video_render(source);
		gs_set_linear_srgb(before);
	}
	gs_projection_pop();
	gs_viewport_pop();
}

void LiveWindow::resizeEvent(QResizeEvent *event)
{
	QWidget::resizeEvent(event);
	const QSize pixels = size() * devicePixelRatioF();
	obs_display_resize(display, pixels.width(), pixels.height());
}

void LiveWindow::timerEvent(QTimerEvent *)
{
	if (obs_weak_source_expired(source)) {
		close();
	}
}

bool LiveWindow::event(QEvent *event)
{
	if (canvas) {
		const bool isEnd =
			event->type() == QEvent::MouseButtonDblClick ||
			(event->type() == QEvent::KeyPress && static_cast<QKeyEvent *>(event)->key() == Qt::Key_Escape);
		if (isEnd) {
			close();
			return true;
		}
	} else if (sendToSource(event)) {
		return true;
	}
	return QWidget::event(event);
}

bool LiveWindow::locate(QPointF position, obs_mouse_event &event) const
{
	const QSize picture = pictureSize();
	const QRect place = picturePlace(size() * devicePixelRatioF());
	if (picture.isEmpty() || place.isEmpty()) {
		return false;
	}
	const QPointF inside = position * devicePixelRatioF() - place.topLeft();
	event.x = int(inside.x() * picture.width() / place.width());
	event.y = int(inside.y() * picture.height() / place.height());
	return QRect(QPoint(), picture).contains(event.x, event.y);
}

bool LiveWindow::sendToSource(QEvent *event)
{
	const OBSSourceAutoRelease strong = obs_weak_source_get_source(source);
	if (!strong) {
		return false;
	}
	obs_mouse_event mouse = {};
	switch (event->type()) {
	case QEvent::MouseButtonPress:
	case QEvent::MouseButtonDblClick:
	case QEvent::MouseButtonRelease: {
		const auto *click = static_cast<QMouseEvent *>(event);
		int button = MOUSE_LEFT;
		if (click->button() == Qt::MiddleButton) {
			button = MOUSE_MIDDLE;
		} else if (click->button() == Qt::RightButton) {
			button = MOUSE_RIGHT;
		} else if (click->button() != Qt::LeftButton) {
			return false;
		}
		mouse.modifiers = modifiersOf(click);
		const bool isRelease = event->type() == QEvent::MouseButtonRelease;
		// A release counts everywhere, or the button would stay down.
		if (locate(click->position(), mouse) || isRelease) {
			const int count = event->type() == QEvent::MouseButtonDblClick ? 2 : 1;
			obs_source_send_mouse_click(strong, &mouse, button, isRelease, count);
		}
		return true;
	}
	case QEvent::MouseMove: {
		const auto *move = static_cast<QMouseEvent *>(event);
		mouse.modifiers = modifiersOf(move);
		const bool isInside = locate(move->position(), mouse);
		obs_source_send_mouse_move(strong, &mouse, !isInside);
		return true;
	}
	case QEvent::Leave:
		obs_source_send_mouse_move(strong, &mouse, true);
		return false;
	case QEvent::Wheel: {
		const auto *wheel = static_cast<QWheelEvent *>(event);
		mouse.modifiers = modifiersOf(wheel);
		const QPoint way = wheel->pixelDelta().isNull() ? wheel->angleDelta() : wheel->pixelDelta();
		if (locate(wheel->position(), mouse)) {
			obs_source_send_mouse_wheel(strong, &mouse, way.x(), way.y());
		}
		return true;
	}
	case QEvent::FocusIn:
	case QEvent::FocusOut:
		obs_source_send_focus(strong, event->type() == QEvent::FocusIn);
		return false;
	case QEvent::KeyPress:
	case QEvent::KeyRelease: {
		const auto *press = static_cast<QKeyEvent *>(event);
		QByteArray text = press->text().toUtf8();
		obs_key_event key = {};
		key.modifiers = modifiersOf(press);
		if (press->modifiers().testFlag(Qt::KeypadModifier)) {
			key.modifiers |= INTERACT_IS_KEY_PAD;
		}
		key.text = text.data();
		key.native_modifiers = press->nativeModifiers();
		key.native_scancode = press->nativeScanCode();
		key.native_vkey = press->nativeVirtualKey();
		obs_source_send_key_click(strong, &key, event->type() == QEvent::KeyRelease);
		return true;
	}
	default:
		return false;
	}
}
