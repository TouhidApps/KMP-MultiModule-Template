package com.touhidapps.common.localization

interface Strings {
    val appName: String
    val appSlogan: String
    val home: String
    val titleAboutUs: String
    val alert: String
    val thisWillOpenBrowserLink: String
    val okContinue: String
    val loadFlowers: String
    val totalItemShowing: String
    val privacyPolicy: String
    val thirdPartyLicense: String
    val prominentDisclosure: String
    val engineeringTools: String
    val contactUs: String
    val language: String
    val more: String
    val notifications: String
    val notificationsEmpty: String
    val markAllRead: String
    val settings: String
    val darkMode: String

    // Common
    val flowerList: String
    val flowerDetails: String
    val active: String
    val inactive: String
    val ok: String
    val cancel: String
    val tryAgain: String
    val errorOffline: String
    val errorTimeout: String
    val errorUnauthorized: String
    val errorNotFound: String
    val errorServer: String
    val errorMaintenance: String
    val errorUnknown: String
    val welcomeTitle: String
    val welcomeMessage: String
    val getStarted: String
    val updateAvailableTitle: String
    val updateRequiredTitle: String
    val updateRequiredMessage: String
    val updateNow: String
    val later: String
    val maintenanceTitle: String
    val maintenanceMessage: String
    val maintenanceUpcomingTitle: String
    fun updateAvailableMessage(version: String): String
    fun maintenanceEndsAt(time: String): String
    /** [end] is null when the window has no known end. */
    fun maintenanceUpcomingMessage(start: String, end: String?): String
}
