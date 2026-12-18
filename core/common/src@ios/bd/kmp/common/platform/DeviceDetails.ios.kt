package bd.kmp.common.platform

import platform.UIKit.UIDevice

actual fun currentDeviceDetails(): DeviceDetails {
    val device = UIDevice.currentDevice
    return DeviceDetails.of(osVersion = device.systemVersion, model = device.model)
}
