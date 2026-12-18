package bd.kmp.ui.nav

import androidx.navigation3.runtime.NavKey
import kotlinx.serialization.ExperimentalSerializationApi
import kotlinx.serialization.PolymorphicSerializer
import kotlinx.serialization.descriptors.elementNames
import kotlinx.serialization.json.Json
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNotNull
import kotlin.test.assertTrue

class NavSerializationTest {

    /**
     * Restoring the back stack (Android process death, rotation) needs every
     * Route registered. A missing one crashes the app on restore.
     */
    @OptIn(ExperimentalSerializationApi::class)
    @Test
    fun everyRouteIsRegisteredForSavedState() {
        val subclassNames = Route.serializer().descriptor.getElementDescriptor(1).elementNames.toList()
        assertTrue(subclassNames.isNotEmpty())
        val missing = subclassNames.filter { navSerializersModule.getPolymorphic(NavKey::class, it) == null }
        assertEquals(emptyList(), missing, "Register these routes in navSerializersModule")
    }

    @Test
    fun routesWithArgumentsSurviveARoundTrip() {
        val json = Json { serializersModule = navSerializersModule }
        val serializer = PolymorphicSerializer(NavKey::class)
        val routes: List<NavKey> = listOf(
            Route.FlowerDetails(flowerId = 7),
            Route.AboutNext(Route.AboutNext.Data(title = "Licenses", aboutType = "license")),
            Route.EmailCode(email = "sam@example.com"),
            Route.Profile,
            Route.ChangePassword(hasPassword = false),
            Route.ChangeEmail,
            Route.DeleteAccount(hasPassword = false),
            Route.Home,
            Route.Notices,
            Route.Help,
            Route.Feedback,
            Route.NoticeDetails(noticeId = "01a2b3"),
        )
        routes.forEach { route ->
            val restored = json.decodeFromString(serializer, json.encodeToString(serializer, route))
            assertNotNull(restored)
            assertEquals(route, restored)
        }
    }
}
