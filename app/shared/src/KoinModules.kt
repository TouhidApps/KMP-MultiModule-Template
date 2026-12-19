package bd.kmp.app

import bd.kmp.network.telemetry.TelemetryUploader
import bd.kmp.network.telemetry.TelemetryApi
import bd.kmp.network.telemetry.AppInfo
import bd.kmp.network.telemetry.AppEventSink
import bd.kmp.network.telemetry.AppErrorReporter
import bd.kmp.core.common.Analytics
import bd.kmp.common.logging.ReportingLogger
import bd.kmp.common.logging.ErrorReporter
import bd.kmp.common.analytics.AnalyticsTracker
import bd.kmp.about.di.aboutModule
import bd.kmp.auth.di.authModule
import bd.kmp.appstatus.di.appStatusModule
import bd.kmp.common.config.InstallationId
import bd.kmp.common.config.RemoteConfig
import bd.kmp.common.env.AppEnvironment
import bd.kmp.common.env.GeneratedEnvironment
import bd.kmp.common.logging.AppLogger
import bd.kmp.common.logging.ConsoleLogger
import bd.kmp.common.logging.NoOpLogger
import bd.kmp.flowers.di.flowersModule
import bd.kmp.home.di.homeModule
import bd.kmp.core.preferences.AppPreferences
import bd.kmp.core.preferences.AppPreferencesImpl
import bd.kmp.core.preferences.InstallationIdStore
import bd.kmp.core.preferences.KeyValueStore
import bd.kmp.core.preferences.SettingsKeyValueStore
import bd.kmp.feature.alertwelcome.alertWelcomeModule
import bd.kmp.language.di.languageModule
import bd.kmp.more.di.moreModule
import bd.kmp.network.AccountSignal
import bd.kmp.network.ApiTokenRefresher
import bd.kmp.network.device.DeviceApp
import bd.kmp.network.device.DeviceRegistration
import bd.kmp.network.device.DeviceSource
import bd.kmp.common.device.NoPushTokens
import bd.kmp.common.push.PushTaps
import bd.kmp.common.device.PushTokenSource
import bd.kmp.common.platform.currentDeviceDetails
import bd.kmp.ui.LocalizationManager
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.flow.merge
import bd.kmp.network.MaintenanceSignal
import bd.kmp.network.NetworkConfig
import bd.kmp.network.NoTokenProvider
import bd.kmp.network.RefreshingTokenProvider
import bd.kmp.network.SessionSignal
import bd.kmp.network.TokenProvider
import bd.kmp.network.TokenStore
import bd.kmp.network.config.AppConfigClient
import bd.kmp.network.config.AppConfigRepository
import bd.kmp.network.config.AppConfigRepositoryImpl
import bd.kmp.network.config.AppConfigSource
import bd.kmp.network.NetworkStatus
import bd.kmp.network.cache.ResponseCache
import bd.kmp.network.createHttpClient
import bd.kmp.common.platform.currentAppPlatform
import bd.kmp.notification.di.notificationModule
import bd.kmp.notice.di.noticeModule
import bd.kmp.help.di.helpModule
import bd.kmp.settings.di.settingsModule
import io.ktor.client.HttpClient
import org.koin.core.module.Module
import org.koin.core.qualifier.named
import org.koin.dsl.module
import bd.kmp.user.di.userModule

/** The client that refreshes tokens; it never sends one itself. */
private val RefreshClient = named("refresh")

/**
 * Shared infrastructure, provided once. Platform-only bindings (a Room
 * database, Firebase) live in each app's own Koin module.
 */
val coreModule: Module = module {
    single<AppEnvironment> { GeneratedEnvironment.current }
    // Errors also go to the server's app errors (docs/features/app-telemetry.md). The
    // reporter is looked up when the first error comes: it needs the HttpClient,
    // which needs this logger.
    single<AppLogger> {
        val koin = getKoin()
        ReportingLogger(
            console = if (get<AppEnvironment>().isDebug) ConsoleLogger else NoOpLogger,
            reporter = ErrorReporter { tag, message, throwable -> koin.get<AppErrorReporter>().report(tag, message, throwable) },
        )
    }

    single { get<AppEnvironment>().let { NetworkConfig(baseUrl = it.baseUrl, isDebug = it.isDebug) } }
    single { MaintenanceSignal() }
    single { SessionSignal() }
    single { AccountSignal() }
    // Pushes tapped in the tray: Android's MainActivity hands them over.
    single { PushTaps() }
    // Sign-in tokens (docs/features/app-tokens.md). SecureStorage is bound
    // by each platform's Koin module.
    single<TokenStore> { SecureTokenStore(get()) }
    // Sends no token, so a refresh can never start another refresh.
    // Online or not, for the offline banner: every request reports whether it reached the server.
    single { NetworkStatus() }
    single<HttpClient>(RefreshClient) { createHttpClient(get(), NoTokenProvider, get(), get(), networkStatus = get()) }
    single<TokenProvider> { RefreshingTokenProvider(get(), ApiTokenRefresher(get(RefreshClient)), get()) }
    single<HttpClient> { createHttpClient(get(), get(), get(), get(), networkStatus = get()) }

    single<AppPreferences> { AppPreferencesImpl() }
    single<KeyValueStore> { SettingsKeyValueStore() }
    // Saved answers of public read APIs, shown at once and offline (docs/features/offline-cache.md).
    single<ResponseCache> { PreferencesResponseCache(get()) }
    single<InstallationId> { InstallationIdStore(get()) }

    // Remote config (docs/features/remote-config.md): one instance, so the
    // switches features read follow every refresh feature/appStatus makes.
    single {
        val installationId = get<InstallationId>()
        AppConfigRepositoryImpl(
            api = AppConfigSource(get()),
            cache = PreferencesAppConfigCache(get()),
            client = AppConfigClient(
                platform = currentAppPlatform.apiValue,
                build = get<AppEnvironment>().versionCode,
                installationId = installationId::get,
            ),
        )
    }
    single<AppConfigRepository> { get<AppConfigRepositoryImpl>() }
    single<RemoteConfig> { get<AppConfigRepositoryImpl>() }

    // Error tracking and analytics (docs/features/app-telemetry.md): queued on the
    // device, masked, sent in batches; both obey their switch in remote config.
    single {
        val env = get<AppEnvironment>()
        val device = currentDeviceDetails()
        AppInfo(currentAppPlatform.apiValue, env.versionName, env.versionCode, device.osVersion, device.model)
    }
    single { TelemetryApi(get(), get()) }
    single {
        AppErrorReporter(
            api = get(),
            app = get(),
            remoteConfig = get(),
            crashes = PreferencesPendingCrashStore(get()),
            currentScreen = { get<AnalyticsTracker>().currentScreen },
        )
    }
    single { AppEventSink(get(), get(), get()) }
    // Firebase (where a platform binds it) and the server's counts get every event.
    single { AnalyticsTracker(listOf(get<Analytics>(), get<AppEventSink>())) }
    single { TelemetryUploader(get(), get()) }

    // Device check-ins (docs/features/devices.md), started from App.kt.
    // Android binds an FCM PushTokenSource when it has a Firebase project.
    single {
        val env = get<AppEnvironment>()
        DeviceRegistration(
            api = DeviceSource(get()),
            app = DeviceApp(
                platform = currentAppPlatform.apiValue,
                appVersion = env.versionName,
                build = env.versionCode,
                testBuild = !env.isProduction || env.isDebug,
            ),
            installationId = get(),
            details = ::currentDeviceDetails,
            language = { LocalizationManager.currentLanguage.name.lowercase() },
            pushTokens = getOrNull<PushTokenSource>() ?: NoPushTokens,
            accountChanges = merge(get<AccountSignal>().changes, get<SessionSignal>().signedOut),
            scope = CoroutineScope(SupervisorJob() + Dispatchers.Default),
            logger = get(),
        )
    }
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
    authModule,
    userModule,
    notificationModule,
    noticeModule,
    helpModule,
    settingsModule,
)
