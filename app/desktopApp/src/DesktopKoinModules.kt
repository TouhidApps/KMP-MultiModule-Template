package bd.kmp.app

import bd.kmp.common.network.AlwaysConnected
import bd.kmp.common.network.ConnectivitySource
import bd.kmp.core.common.Analytics
import bd.kmp.core.common.NoOpAnalytics
import bd.kmp.core.database.AppDatabase
import bd.kmp.core.database.buildDatabase
import bd.kmp.core.database.jvmDatabaseBuilder
import bd.kmp.common.env.AppEnvironment
import bd.kmp.security.FileSecureStorage
import bd.kmp.security.SecureStorage
import java.nio.file.Path
import org.koin.core.module.Module
import org.koin.dsl.module

/**
 * Bindings that need a desktop (JVM)-only API, so they can't live in
 * [appModules]. Combined with it in `main()`.
 */
val desktopKoinModule: Module = module {
    // Tokens in a file only the user can read, one per environment.
    single<SecureStorage> {
        val env = get<AppEnvironment>().name.name.lowercase()
        FileSecureStorage(Path.of(System.getProperty("user.home"), ".kmp-multimodule-template", env))
    }
    single<AppDatabase> { buildDatabase(jvmDatabaseBuilder()) }

    // core/firebase doesn't target jvm (see its module.yaml), so desktop
    // always gets the no-op — there's no "real" alternative to swap in here.
    // The JVM has no network events: failed requests alone say "offline".
    single<ConnectivitySource> { AlwaysConnected }
    single<Analytics> { NoOpAnalytics }
}
