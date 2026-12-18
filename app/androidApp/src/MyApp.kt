package bd.kmp.app

import android.app.Application
import bd.kmp.core.firebase.androidInitializeFirebase
import bd.kmp.core.firebase.generatedFirebaseConfig
import bd.kmp.common.localization.StringsEn
import bd.kmp.common.push.PushEvent
import bd.kmp.common.push.PushEventReporter
import bd.kmp.core.firebase.PushMessages
import org.koin.android.ext.android.get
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

        // Pushes shown by core/firebase are reported as received.
        val reporter: PushEventReporter = get()
        PushMessages.onReceived = { data -> data["push_id"]?.let { reporter.report(it, PushEvent.Received) } }
        PushMessages.channelName = StringsEn.notifications
    }
}
