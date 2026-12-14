package bd.kmp.app

import bd.kmp.about.di.aboutModule
import bd.kmp.appstatus.di.LocaleProvider
import bd.kmp.appstatus.di.appStatusModule
import bd.kmp.common.env.AppEnvironment
import bd.kmp.common.env.GeneratedEnvironment
import bd.kmp.common.logging.AppLogger
import bd.kmp.common.logging.ConsoleLogger
import bd.kmp.common.logging.NoOpLogger
import bd.kmp.flowers.di.flowersModule
import bd.kmp.home.di.homeModule
import bd.kmp.core.preferences.AppPreferences
import bd.kmp.core.preferences.AppPreferencesImpl
import bd.kmp.core.preferences.KeyValueStore
import bd.kmp.core.preferences.SettingsKeyValueStore
import bd.kmp.feature.alertwelcome.alertWelcomeModule
import bd.kmp.language.di.languageModule
import bd.kmp.more.di.moreModule
import bd.kmp.network.MaintenanceSignal
import bd.kmp.network.NetworkConfig
import bd.kmp.network.NoTokenProvider
import bd.kmp.network.TokenProvider
import bd.kmp.network.createHttpClient
import bd.kmp.notification.di.notificationModule
import bd.kmp.settings.di.settingsModule
import bd.kmp.ui.LocalizationManager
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
