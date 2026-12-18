package bd.kmp.app

import bd.kmp.common.network.ConnectivitySource
import bd.kmp.common.network.IosConnectivity
import bd.kmp.core.common.Analytics
import bd.kmp.core.common.NoOpAnalytics
import bd.kmp.core.database.AppDatabase
import bd.kmp.core.database.buildDatabase
import bd.kmp.core.database.iosDatabaseBuilder
import bd.kmp.security.KeychainSecureStorage
import bd.kmp.security.SecureStorage
import platform.Foundation.NSBundle
import org.koin.core.module.Module
import org.koin.dsl.module

/**
 * Bindings that need an iOS-only API, so they can't live in [appModules].
 * Combined with it in [ViewController].
 */
val iosKoinModule: Module = module {
    // Tokens in the Keychain, one service per app (UAT and PROD apart).
    single<SecureStorage> { KeychainSecureStorage(service = NSBundle.mainBundle.bundleIdentifier ?: "bd.kmp.app") }
    single<AppDatabase> { buildDatabase(iosDatabaseBuilder()) }

    // core/firebase is Android-only (see its module.yaml) — GitLive's iOS
    // binding needs native Firebase frameworks linked via CocoaPods/SPM,
    // which Amper can't wire — so iOS always gets the no-op.
    single<ConnectivitySource> { IosConnectivity() }
    single<Analytics> { NoOpAnalytics }
}
