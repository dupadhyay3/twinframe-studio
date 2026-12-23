// Writes what libobs, plugins and Qt report to a file (UX-11).

#include "bridge.h"

#include <QDateTime>
#include <QFile>
#include <QMutex>

#include <cstdio>

namespace {

QMutex mutex;
QFile file;

const char *levelName(int level)
{
	switch (level) {
	case LOG_ERROR:
		return "error";
	case LOG_WARNING:
		return "warning";
	case LOG_INFO:
		return "info";
	default:
		return "debug";
	}
}

// Runs on any thread.
void write(int level, const char *format, va_list args, void *)
{
	if (level > LOG_INFO) {
		return;
	}
	char text[4096];
	vsnprintf(text, sizeof(text), format, args);
	const QByteArray line = QTime::currentTime().toString(QStringLiteral("HH:mm:ss.zzz ")).toUtf8() +
				levelName(level) + ": " + text + '\n';
	const QMutexLocker locker(&mutex);
	fputs(line.constData(), stderr);
	file.write(line);
	// So that the last lines are there after a crash.
	file.flush();
}

void writeQt(QtMsgType type, const QMessageLogContext &, const QString &message)
{
	const int level = type == QtDebugMsg || type == QtInfoMsg ? LOG_INFO : LOG_WARNING;
	blog(level, "[interface] %s", message.toUtf8().constData());
}

} // namespace

const char *tf_log_open(const char *folder)
{
	static QByteArray path;
	const QString name = QDateTime::currentDateTime().toString(QStringLiteral("'log 'yyyy-MM-dd hh-mm-ss'.txt'"));
	path = folder + QByteArrayLiteral("/") + name.toUtf8();
	file.setFileName(QString::fromUtf8(path));
	const bool opened = file.open(QIODevice::WriteOnly | QIODevice::Append);
	base_set_log_handler(write, nullptr);
	qInstallMessageHandler(writeQt);
	return opened ? path.constData() : nullptr;
}

void tf_log(bool is_error, const char *text)
{
	blog(is_error ? LOG_ERROR : LOG_INFO, "[app] %s", text);
}
