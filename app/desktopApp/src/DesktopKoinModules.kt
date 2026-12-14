package bd.kmp.app

import bd.kmp.core.common.Analytics
import bd.kmp.core.common.NoOpAnalytics
import bd.kmp.core.database.AppDatabase
import bd.kmp.core.database.buildDatabase
import bd.kmp.core.database.jvmDatabaseBuilder
import org.koin.core.module.Module
import org.koin.dsl.module

/**
 * Bindings that need a desktop (JVM)-only API, so they can't live in
 * [appModules]. Combined with it in `main()`.
 */
val desktopKoinModule: Module = module {
    single<AppDatabase> { buildDatabase(jvmDatabaseBuilder()) }

    // core/firebase doesn't target jvm (see its module.yaml), so desktop
    // always gets the no-op — there's no "real" alternative to swap in here.
    single<Analytics> { NoOpAnalytics }
}
