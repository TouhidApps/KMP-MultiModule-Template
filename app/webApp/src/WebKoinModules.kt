package bd.kmp.app

import bd.kmp.common.network.BrowserConnectivity
import bd.kmp.common.network.ConnectivitySource
import bd.kmp.core.common.Analytics
import bd.kmp.core.common.NoOpAnalytics
import bd.kmp.security.InMemorySecureStorage
import bd.kmp.security.SecureStorage
import org.koin.core.module.Module
import org.koin.dsl.module

/**
 * Bindings that need a web (wasmJs)-only API, so they can't live in
 * [appModules]. Combined with it in `main()`.
 */
val webKoinModule: Module = module {
    // Browsers have no safe place for tokens: memory only, so a reload
    // signs out. Use an HttpOnly cookie session if the web app needs more.
    single<SecureStorage> { InMemorySecureStorage() }
    // core/database and core/firebase don't target wasmJs (see their
    // module.yaml files), so web always gets the no-op — there's no "real"
    // alternative to swap in here for either.
    single<ConnectivitySource> { BrowserConnectivity() }
    single<Analytics> { NoOpAnalytics }
}
