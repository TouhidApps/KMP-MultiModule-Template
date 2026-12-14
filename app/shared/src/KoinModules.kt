package com.touhidapps.kmp

import com.touhidapps.about.di.aboutModule
import com.touhidapps.appstatus.di.LocaleProvider
import com.touhidapps.appstatus.di.appStatusModule
import com.touhidapps.common.env.AppEnvironment
import com.touhidapps.common.env.GeneratedEnvironment
import com.touhidapps.common.logging.AppLogger
import com.touhidapps.common.logging.ConsoleLogger
import com.touhidapps.common.logging.NoOpLogger
import com.touhidapps.flowers.di.flowersModule
import com.touhidapps.home.di.homeModule
import com.touhidapps.kmp.core.preferences.AppPreferences
import com.touhidapps.kmp.core.preferences.AppPreferencesImpl
import com.touhidapps.kmp.core.preferences.KeyValueStore
import com.touhidapps.kmp.core.preferences.SettingsKeyValueStore
import com.touhidapps.kmp.feature.alertwelcome.alertWelcomeModule
import com.touhidapps.language.di.languageModule
import com.touhidapps.more.di.moreModule
import com.touhidapps.network.MaintenanceSignal
import com.touhidapps.network.NetworkConfig
import com.touhidapps.network.NoTokenProvider
import com.touhidapps.network.TokenProvider
import com.touhidapps.network.createHttpClient
import com.touhidapps.notification.di.notificationModule
import com.touhidapps.settings.di.settingsModule
import com.touhidapps.ui.LocalizationManager
import io.ktor.client.HttpClient
import org.koin.core.module.Module
import org.koin.dsl.module

/**
 * Shared infrastructure, provided once. Platform-only bindings (a Room
 * database, Firebase) live in each app's own Koin module.
 */
val coreModule: Module = module {
    single<AppEnvironment> { GeneratedEnvironment.current }
    single<AppLogger> { if (get<AppEnvironment>().isDebug) ConsoleLogger else NoOpLogger }

    single { get<AppEnvironment>().let { NetworkConfig(baseUrl = it.baseUrl, isDebug = it.isDebug) } }
    // Replace with a SecureStorage-backed provider once the app has sign-in.
    single<TokenProvider> { NoTokenProvider }
    single { MaintenanceSignal() }
    single<HttpClient> { createHttpClient(get(), get(), get(), get()) }

    single<AppPreferences> { AppPreferencesImpl() }
    single<KeyValueStore> { SettingsKeyValueStore() }
    single<() -> String>(LocaleProvider) { { LocalizationManager.currentLanguage.name.lowercase() } }
}

/** Every module the app starts Koin with, besides the platform module. */
val appModules: List<Module> = listOf(
    coreModule,
    appStatusModule,
    alertWelcomeModule,
    homeModule,
    flowersModule,
    languageModule,
    aboutModule,
    moreModule,
    notificationModule,
    settingsModule,
)
