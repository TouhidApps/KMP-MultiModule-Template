package bd.kmp.notification

import bd.kmp.common.error.UiError
import bd.kmp.common.push.PushEvent
import bd.kmp.common.push.PushTaps
import bd.kmp.network.NetworkError
import bd.kmp.network.ResultNet
import bd.kmp.notification.domain.PushTapHandler
import bd.kmp.notification.domain.model.AppPage
import bd.kmp.notification.domain.model.PushAction
import bd.kmp.notification.domain.usecase.GetInboxUseCase
import bd.kmp.notification.domain.usecase.MarkAllPushesReadUseCase
import bd.kmp.notification.domain.usecase.MarkPushReadUseCase
import bd.kmp.notification.domain.usecase.RefreshUnreadUseCase
import bd.kmp.notification.fake.FakeInboxRepository
import bd.kmp.notification.fake.FakeReporter
import bd.kmp.notification.fake.item
import bd.kmp.notification.presentation.NotificationActions
import bd.kmp.notification.presentation.NotificationEvents
import bd.kmp.notification.presentation.NotificationViewModel
import bd.kmp.notification.presentation.badge.NotificationBadgeViewModel
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.ExperimentalCoroutinesApi
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.launch
import kotlinx.coroutines.test.StandardTestDispatcher
import kotlinx.coroutines.test.advanceUntilIdle
import kotlinx.coroutines.test.resetMain
import kotlinx.coroutines.test.runCurrent
import kotlinx.coroutines.test.runTest
import kotlinx.coroutines.test.setMain
import kotlin.test.AfterTest
import kotlin.test.BeforeTest
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertNull
import kotlin.test.assertTrue

@OptIn(ExperimentalCoroutinesApi::class)
class NotificationViewModelsTest {

    private val dispatcher = StandardTestDispatcher()
    private val repository = FakeInboxRepository()
    private val reporter = FakeReporter()

    @BeforeTest fun setUp() = Dispatchers.setMain(dispatcher)
    @AfterTest fun tearDown() = Dispatchers.resetMain()

    private fun listViewModel() = NotificationViewModel(
        getInbox = GetInboxUseCase(repository),
        markRead = MarkPushReadUseCase(repository),
        markAllRead = MarkAllPushesReadUseCase(repository),
        reporter = reporter,
    )

    @Test
    fun theListLoadsOnStart() = runTest(dispatcher) {
        val vm = listViewModel()
        advanceUntilIdle()
        assertEquals(listOf("p1", "p2"), vm.state.value.items.map { it.id })
        assertFalse(vm.state.value.isLoading)
        assertNull(vm.state.value.error)
    }

    @Test
    fun aFailureShowsATypedError() = runTest(dispatcher) {
        repository.items = ResultNet.Error(NetworkError.NoInternet())
        val vm = listViewModel()
        advanceUntilIdle()
        assertEquals(UiError.Offline, vm.state.value.error)
    }

    @Test
    fun openingAnUnreadItemMarksItReadReportsItAndPerformsItsAction() = runTest(dispatcher) {
        val target = item("p1", action = PushAction.OpenPage(AppPage.Profile))
        repository.items = ResultNet.Success(listOf(target))
        val vm = listViewModel()
        advanceUntilIdle()
        var action: NotificationActions? = null
        backgroundScope.launch { action = vm.actions.first() }
        runCurrent()

        vm.onEvent(NotificationEvents.Open(target))
        runCurrent()

        assertTrue(vm.state.value.items.single().isRead)
        assertEquals(listOf(listOf("p1")), repository.markedRead)
        assertEquals(listOf("p1" to PushEvent.ListOpened), reporter.events)
        assertEquals(NotificationActions.Perform(PushAction.OpenPage(AppPage.Profile)), action)
    }

    @Test
    fun openingAReadItemDoesNotMarkItAgain() = runTest(dispatcher) {
        val vm = listViewModel()
        advanceUntilIdle()
        vm.onEvent(NotificationEvents.Open(item("p2", isRead = true)))
        advanceUntilIdle()
        assertTrue(repository.markedRead.isEmpty())
        assertEquals(listOf("p2" to PushEvent.ListOpened), reporter.events)
    }

    @Test
    fun markAllReadMarksEveryItem() = runTest(dispatcher) {
        val vm = listViewModel()
        advanceUntilIdle()
        vm.onEvent(NotificationEvents.MarkAllRead)
        advanceUntilIdle()
        assertTrue(vm.state.value.items.all { it.isRead })
        assertEquals(1, repository.markedAllRead)
    }

    @Test
    fun theBadgeShowsTheUnreadCountAndRefreshes() = runTest(dispatcher) {
        repository.unread.value = 3
        val vm = NotificationBadgeViewModel(RefreshUnreadUseCase(repository), repository.unread)
        vm.refresh()
        advanceUntilIdle()
        assertEquals(3, vm.unread.value)
        assertEquals(1, repository.unreadRefreshes)

        repository.unread.value = 0
        advanceUntilIdle()
        assertEquals(0, vm.unread.value)
    }

    @Test
    fun aTappedPushIsReportedOpenedAndItsActionComesOnce() = runTest(dispatcher) {
        val taps = PushTaps()
        val handler = PushTapHandler(taps, reporter)
        val actions = mutableListOf<PushAction>()
        backgroundScope.launch { handler.actions.collect { actions += it } }
        runCurrent()

        taps.tapped(mapOf("push_id" to "0193a5b2-7c1d-7e8f-9a0b-1c2d3e4f5a6b", "type" to "deeplink", "target" to "settings"))
        runCurrent()
        taps.tapped(mapOf("type" to "default"))
        runCurrent()

        assertEquals(listOf<PushAction>(PushAction.OpenPage(AppPage.Settings)), actions)
        assertEquals(listOf("0193a5b2-7c1d-7e8f-9a0b-1c2d3e4f5a6b" to PushEvent.Opened), reporter.events)
        assertNull(taps.pending.value)
    }
}
