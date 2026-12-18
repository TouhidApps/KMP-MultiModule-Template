package bd.kmp.app

import android.Manifest
import android.content.Intent
import android.content.pm.PackageManager
import android.os.Build
import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.runtime.Composable
import androidx.compose.ui.tooling.preview.Preview
import bd.kmp.common.push.PushTaps
import bd.kmp.core.firebase.PushIntents
import bd.kmp.core.firebase.generatedFirebaseConfig
import bd.kmp.core.firebase.notificationPermissionChanged
import org.koin.android.ext.android.inject

class MainActivity : ComponentActivity() {

    private val pushTaps: PushTaps by inject()

    private val askNotifications =
        registerForActivityResult(ActivityResultContracts.RequestPermission()) { notificationPermissionChanged() }

    override fun onCreate(savedInstanceState: Bundle?) {
        enableEdgeToEdge()
        super.onCreate(savedInstanceState)
        // Only on a fresh start: after a rotation the same intent comes back.
        if (savedInstanceState == null) {
            handlePushTap(intent)
            askForNotificationsIfNeeded()
        }
        setContent {
            App()
        }
    }

    override fun onNewIntent(intent: Intent) {
        super.onNewIntent(intent)
        handlePushTap(intent)
    }

    private fun handlePushTap(intent: Intent?) {
        PushIntents.dataFrom(intent)?.let(pushTaps::tapped)
    }

    /** Android 13+ needs the user's yes for notifications; only asked when this build has push. */
    private fun askForNotificationsIfNeeded() {
        if (Build.VERSION.SDK_INT < Build.VERSION_CODES.TIRAMISU || generatedFirebaseConfig == null) return
        val granted = checkSelfPermission(Manifest.permission.POST_NOTIFICATIONS) == PackageManager.PERMISSION_GRANTED
        if (!granted) askNotifications.launch(Manifest.permission.POST_NOTIFICATIONS)
    }
}

@Preview
@Composable
fun AppAndroidPreview() {
    App()
}
