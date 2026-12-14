package com.touhidapps.appstatus.presentation.ui

import kotlinx.datetime.LocalDateTime
import kotlinx.datetime.TimeZone
import kotlinx.datetime.format
import kotlinx.datetime.format.char
import kotlinx.datetime.toLocalDateTime
import kotlin.time.Instant

private val displayFormat = LocalDateTime.Format {
    day(); char(' ')
    monthName(kotlinx.datetime.format.MonthNames.ENGLISH_ABBREVIATED); char(' ')
    hour(); char(':'); minute()
}

/** "02 Nov 20:00" in the device's time zone. Never a raw ISO string. */
internal fun Instant.toDisplayTime(): String =
    toLocalDateTime(TimeZone.currentSystemDefault()).format(displayFormat)
