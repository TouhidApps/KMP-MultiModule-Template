package bd.kmp.common.platform

actual fun currentDeviceDetails(): DeviceDetails = DeviceDetails.of(
    osVersion = "${System.getProperty("os.name").orEmpty()} ${System.getProperty("os.version").orEmpty()}",
    model = System.getProperty("os.arch"),
)
