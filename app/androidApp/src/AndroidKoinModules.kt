package com.touhidapps.kmp

import com.touhidapps.kmp.core.common.Analytics
import com.touhidapps.kmp.core.common.NoOpAnalytics
import com.touhidapps.kmp.core.database.AppDatabase
import com.touhidapps.kmp.core.database.androidDatabaseBuilder
import com.touhidapps.kmp.core.database.buildDatabase
import com.touhidapps.kmp.core.firebase.FirebaseAnalytics
import com.touhidapps.kmp.core.firebase.generatedFirebaseConfig
import org.koin.android.ext.koin.androidContext
import org.koin.core.module.Module
import org.koin.dsl.module

/**
 * Bindings that need an Android `Context` or another platform-only API, so
 * they can't live in [appModules]. Combined with them in [MyApp.onCreate].
 */
val androidKoinModule: Module = module {
    single<AppDatabase> { buildDatabase(androidDatabaseBuilder(androidContext())) }

    // Real analytics only when this environment has a Firebase project.
    single<Analytics> { if (generatedFirebaseConfig != null) FirebaseAnalytics else NoOpAnalytics }
}
