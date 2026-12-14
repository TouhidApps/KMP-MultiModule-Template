package com.touhidapps.common.localization

object StringsEn : Strings {
    override val appName: String
        get() = "KMP Template MultiModule"
    override val appSlogan: String
        get() = "Kotlin Multiplatform"
    override val home: String
        get() = "Home"
    override val titleAboutUs: String
        get() = "About Us"
    override val alert: String
        get() = "Alert"
    override val thisWillOpenBrowserLink: String
        get() = "This will open browser link, Want to continue?"
    override val okContinue: String
        get() = "Continue"
    override val loadFlowers: String
        get() = "Load Flowers"
    override val totalItemShowing: String
        get() = "Total item showing:"
    override val privacyPolicy: String
        get() = "Privacy Policy"
    override val thirdPartyLicense: String
        get() = "Third Party Licenses"
    override val prominentDisclosure: String
        get() = "Prominent Disclosure"
    override val engineeringTools: String
        get() = "Engineering Tools"
    override val contactUs: String
        get() = "Contact Us"
    override val language: String
        get() = "Language"
    override val more: String
        get() = "More"
    override val notifications: String
        get() = "Notifications"
    override val notificationsEmpty: String
        get() = "No notifications yet"
    override val markAllRead: String
        get() = "Mark all read"
    override val settings: String
        get() = "Settings"
    override val darkMode: String
        get() = "Dark mode"
    override val flowerList: String
        get() = "Flower List"
    override val flowerDetails: String
        get() = "Flower Details"
    override val active: String
        get() = "Active"
    override val inactive: String
        get() = "Inactive"
    override val ok: String
        get() = "OK"
    override val cancel: String
        get() = "Cancel"
    override val tryAgain: String
        get() = "Try again"
    override val errorOffline: String
        get() = "No internet connection. Check your connection and try again."
    override val errorTimeout: String
        get() = "The server took too long to answer. Please try again."
    override val errorUnauthorized: String
        get() = "Your session has ended. Please sign in again."
    override val errorNotFound: String
        get() = "We couldn't find what you were looking for."
    override val errorServer: String
        get() = "Something went wrong on our side. Please try again later."
    override val errorMaintenance: String
        get() = "The app is under maintenance. Please try again soon."
    override val errorUnknown: String
        get() = "Something went wrong. Please try again."
    override val welcomeTitle: String
        get() = "Welcome!"
    override val welcomeMessage: String
        get() = "Thanks for installing. Take a look around. You can change the language and theme any time from Settings."
    override val getStarted: String
        get() = "Get started"
    override val updateAvailableTitle: String
        get() = "New version available"
    override val updateRequiredTitle: String
        get() = "Update required"
    override val updateRequiredMessage: String
        get() = "This version is no longer supported. Please update to continue."
    override val updateNow: String
        get() = "Update"
    override val later: String
        get() = "Later"
    override val maintenanceTitle: String
        get() = "We'll be right back"
    override val maintenanceMessage: String
        get() = "The app is under maintenance. Please try again soon."
    override val maintenanceUpcomingTitle: String
        get() = "Scheduled maintenance"
    override fun updateAvailableMessage(version: String) = "Version $version is ready with improvements and fixes."
    override fun maintenanceEndsAt(time: String) = "Expected back by $time"
    override fun maintenanceUpcomingMessage(start: String, end: String?) =
        if (end == null) "The app will be unavailable from $start." else "The app will be unavailable from $start to $end."
}
