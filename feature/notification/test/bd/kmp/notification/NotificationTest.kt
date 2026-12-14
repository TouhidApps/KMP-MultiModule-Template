package bd.kmp.notification

import bd.kmp.common.error.UiError
import bd.kmp.network.NetworkConfig
import bd.kmp.network.NetworkError
import bd.kmp.network.ResultNet
import bd.kmp.network.createHttpClient
import bd.kmp.notification.data.datasource.remote.api.NotificationApiImpl
import bd.kmp.notification.domain.model.NotificationData
import bd.kmp.notification.domain.model.NotificationListData
import bd.kmp.notification.domain.repository.NotificationRepository
import bd.kmp.notification.domain.usecase.GetNotificationsUseCase
import bd.kmp.notification.domain.usecase.MarkAllNotificationsReadUseCase
import bd.kmp.notification.domain.usecase.MarkNotificationReadUseCase
import bd.kmp.notification.presentation.NotificationEvents
import bd.kmp.notification.presentation.NotificationViewModel
import io.ktor.client.engine.mock.MockEngine
import io.ktor.client.engine.mock.respond
import io.ktor.http.HttpHeaders
import io.ktor.http.headersOf
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.ExperimentalCoroutinesApi
import kotlinx.coroutines.test.UnconfinedTestDispatcher
import kotlinx.coroutines.test.resetMain
import kotlinx.coroutines.test.runTest
import kotlinx.coroutines.test.setMain
import kotlin.test.AfterTest
import kotlin.test.BeforeTest
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue

@OptIn(ExperimentalCoroutinesApi::class)
class NotificationTest {

    @BeforeTest
    fun setUp() = Dispatchers.setMain(UnconfinedTestDispatcher())

    @AfterTest
    fun tearDown() = Dispatchers.resetMain()

    private class FakeRepository(
        var result: ResultNet<NotificationListData, NetworkError> =
            ResultNet.Success(NotificationListData(listOf(NotificationData(1, "Hi", "Body", "2026-01-01")))),
    ) : NotificationRepository {
        override suspend fun getNotifications() = result
        override fun markRead(id: Int) = Unit
        override fun markAllRead() = Unit
    }

    private fun viewModel(repository: NotificationRepository) = NotificationViewModel(
        GetNotificationsUseCase(repository),
        MarkNotificationReadUseCase(repository),
        MarkAllNotificationsReadUseCase(repository),
    )

    @Test
    fun loadsNotificationsOnStart() = runTest {
        assertEquals(1, viewModel(FakeRepository()).state.value.notifications.size)
    }

    @Test
    fun failureShowsATypedError() = runTest {
        val vm = viewModel(FakeRepository(ResultNet.Error(NetworkError.ServerError())))
        assertEquals(UiError.Server, vm.state.value.error)
    }

    @Test
    fun markAllReadMarksEveryItem() = runTest {
        val vm = viewModel(FakeRepository())
        vm.onEvent(NotificationEvents.MarkAllRead)
        assertTrue(vm.state.value.notifications.all { it.isRead })
    }

    @Test
    fun apiCallsARelativePathSoTheUatPrefixIsKept() = runTest {
        var path = ""
        val engine = MockEngine { request ->
            path = request.url.encodedPath
            respond("""{"notifications":[]}""", headers = headersOf(HttpHeaders.ContentType, "application/json"))
        }
        val client = createHttpClient(NetworkConfig("https://test.local/uat/", isDebug = false), engine = engine)
        NotificationApiImpl(client).getNotifications()
        assertEquals("/uat/api/demo/notifications.php", path)
    }
}
