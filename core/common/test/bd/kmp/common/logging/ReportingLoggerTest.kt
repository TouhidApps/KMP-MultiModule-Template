package bd.kmp.common.logging

import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue

class ReportingLoggerTest {

    private class Recorder : ErrorReporter {
        val reports = mutableListOf<Triple<String, String, Throwable?>>()
        override fun report(tag: String, message: String, throwable: Throwable?) {
            reports += Triple(tag, message, throwable)
        }
    }

    private class Console : AppLogger {
        val lines = mutableListOf<String>()
        override fun debug(tag: String, message: String) {
            lines += "D/$tag $message"
        }
        override fun error(tag: String, message: String, throwable: Throwable?) {
            lines += "E/$tag $message"
        }
    }

    @Test
    fun errorsAreReportedMaskedAndStillPrinted() {
        val reporter = Recorder()
        val console = Console()
        val boom = IllegalStateException("bad")

        ReportingLogger(console, reporter).error("profile.data", "save failed for sam@example.com", boom)

        assertEquals(Triple("profile.data", "save failed for ***", boom), reporter.reports.single())
        assertEquals(listOf("E/profile.data save failed for sam@example.com"), console.lines)
    }

    @Test
    fun debugAndWarningsAreNeverReported() {
        val reporter = Recorder()
        val logger = ReportingLogger(NoOpLogger, reporter)
        logger.debug("Http", "GET /x")
        logger.warn("device", "Check-in failed: no internet")
        assertTrue(reporter.reports.isEmpty())
    }
}
