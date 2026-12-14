package com.touhidapps.kmp

import android.app.Application
import com.touhidapps.kmp.core.firebase.androidInitializeFirebase
import com.touhidapps.kmp.core.firebase.generatedFirebaseConfig
import org.koin.android.ext.koin.androidContext
import org.koin.core.context.startKoin

class MyApp : Application() {

    override fun onCreate() {
        super.onCreate()

        // The UAT or PROD Firebase project, from config/<env>/google-services.json
        // (scripts/use_env.py). Null when the file is missing: Firebase stays off.
        generatedFirebaseConfig?.let { androidInitializeFirebase(this, it) }

        startKoin {
            androidContext(this@MyApp)
            modules(listOf(androidKoinModule) + appModules)
        }
    }
}
