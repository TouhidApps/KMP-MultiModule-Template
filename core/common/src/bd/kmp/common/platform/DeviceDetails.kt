package bd.kmp.common.platform

/** What the device reports about itself at check-in. Null when unknown. */
data class DeviceDetails(val osVersion: String?, val model: String?) {

    companion object {
        /** The server's limit for these fields. */
        const val MAX_LENGTH = 100

        /** Trimmed, cut to [MAX_LENGTH]; blank becomes null. */
        fun of(osVersion: String?, model: String?) = DeviceDetails(osVersion.clean(), model.clean())

        private fun String?.clean(): String? = this?.trim()?.take(MAX_LENGTH)?.takeIf { it.isNotEmpty() }
    }
}

expect fun currentDeviceDetails(): DeviceDetails
