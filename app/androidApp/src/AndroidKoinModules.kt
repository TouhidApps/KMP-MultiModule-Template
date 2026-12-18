package bd.kmp.app

import bd.kmp.common.network.AndroidConnectivity
import bd.kmp.common.network.ConnectivitySource
import bd.kmp.core.common.Analytics
import bd.kmp.core.common.NoOpAnalytics
import bd.kmp.core.database.AppDatabase
import bd.kmp.core.database.androidDatabaseBuilder
import bd.kmp.core.database.buildDatabase
import bd.kmp.common.device.NoPushTokens
import bd.kmp.common.device.PushTokenSource
import bd.kmp.common.push.StoreLink
import bd.kmp.core.firebase.FcmPushTokens
import bd.kmp.core.firebase.FirebaseAnalytics
import bd.kmp.core.firebase.generatedFirebaseConfig
import org.koin.android.ext.koin.androidContext
import bd.kmp.security.AndroidSecureStorage
import bd.kmp.security.SecureStorage
import org.koin.core.module.Module
import org.koin.dsl.module

/**
 * Bindings that need an Android `Context` or another platform-only API, so
 * they can't live in [appModules]. Combined with them in [MyApp.onCreate].
 */
val androidKoinModule: Module = module {
    // Tokens encrypted with a key kept in the Android Keystore.
    single<SecureStorage> { AndroidSecureStorage(androidContext()) }
    single<AppDatabase> { buildDatabase(androidDatabaseBuilder(androidContext())) }

    // Real analytics only when this environment has a Firebase project.
    single<ConnectivitySource> { AndroidConnectivity(androidContext()) }
    single<Analytics> { if (generatedFirebaseConfig != null) FirebaseAnalytics else NoOpAnalytics }

    // FCM token for device check-ins; without a Firebase project, no push.
    single<PushTokenSource> {
        if (generatedFirebaseConfig != null) FcmPushTokens(androidContext()) else NoPushTokens
    }

    // Where an "app update" push sends the user.
    single<StoreLink> {
        val packageName = androidContext().packageName
        StoreLink { "https://play.google.com/store/apps/details?id=$packageName" }
    }
}
