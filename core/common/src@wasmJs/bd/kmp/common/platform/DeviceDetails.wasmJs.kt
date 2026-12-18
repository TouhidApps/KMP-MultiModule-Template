package bd.kmp.common.platform

/** A browser hides the OS and device model; the platform ("web") is enough. */
actual fun currentDeviceDetails(): DeviceDetails = DeviceDetails.of(osVersion = null, model = null)
