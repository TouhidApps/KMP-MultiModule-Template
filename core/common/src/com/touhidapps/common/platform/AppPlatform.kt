package com.touhidapps.common.platform

/** The platform this build runs on, as the backend names it. */
enum class AppPlatform(val apiValue: String) {
    ANDROID("android"),
    IOS("ios"),
    DESKTOP("desktop"),
    WEB("web"),
}

expect val currentAppPlatform: AppPlatform
