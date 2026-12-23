// Writes what libobs, plugins and Qt report to a file (UX-11).

#include "bridge.h"

#include <QDateTime>
#include <QFile>
#include <QMutex>

#include <cstdio>
#include <cstdlib>

#if defined(_WIN32)
#include <windows.h>
#endif

namespace {

QMutex mutex;
QFile file;
QString crashPath;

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

// libobs calls this when it cannot go on. On Windows, that includes every crash,
// with a list of what each thread was doing.
void writeCrash(const char *format, va_list args, void *)
{
	QFile report(crashPath);
	if (report.open(QIODevice::WriteOnly)) {
		report.write(QString::vasprintf(format, args).toUtf8());
		report.close();
	}
#if defined(_WIN32)
	// The usual end waits for threads that the crash can have stopped.
	TerminateProcess(GetCurrentProcess(), 3);
#endif
	std::_Exit(3);
}

} // namespace

const char *tf_log_open(const char *folder)
{
	static QByteArray path;
	const QString name = QDateTime::currentDateTime().toString(QStringLiteral("'/log 'yyyy-MM-dd hh-mm-ss"));
	path = folder + name.toUtf8() + ".txt";
	// Comes after the log when sorted.
	crashPath = QString::fromUtf8(folder) + name + QStringLiteral("_crash.txt");
	base_set_crash_handler(writeCrash, nullptr);
#if defined(_WIN32)
	obs_init_win32_crash_handler();
#endif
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
