package bd.kmp.common.platform

import android.os.Build

actual fun currentDeviceDetails(): DeviceDetails {
    val model = if (Build.MODEL.startsWith(Build.MANUFACTURER, ignoreCase = true)) {
        Build.MODEL
    } else {
        "${Build.MANUFACTURER} ${Build.MODEL}"
    }
    return DeviceDetails.of(osVersion = Build.VERSION.RELEASE, model = model)
}
