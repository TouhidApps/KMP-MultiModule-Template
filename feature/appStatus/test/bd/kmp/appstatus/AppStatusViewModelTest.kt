package bd.kmp.appstatus

import app.cash.turbine.test
import bd.kmp.appstatus.domain.model.AppAlert
import bd.kmp.appstatus.domain.model.UpdateType
import bd.kmp.appstatus.domain.usecase.CheckAppStatusUseCase
import bd.kmp.appstatus.domain.usecase.ResolveAlert
import bd.kmp.appstatus.presentation.AppStatusActions
import bd.kmp.appstatus.presentation.AppStatusEvents
import bd.kmp.appstatus.presentation.AppStatusViewModel
import bd.kmp.network.MaintenanceSignal
import bd.kmp.network.NetworkError
import bd.kmp.network.ResultNet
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
import kotlin.test.assertIs
import kotlin.time.Duration.Companion.hours
import kotlin.time.Duration.Companion.minutes

@OptIn(ExperimentalCoroutinesApi::class)
class AppStatusViewModelTest {

    private val clock = FakeClock()
    private val store = FakeLocalStore()
    private val signal = MaintenanceSignal()

    @BeforeTest
    fun setUp() = Dispatchers.setMain(UnconfinedTestDispatcher())

    @AfterTest
    fun tearDown() = Dispatchers.resetMain()

    private fun viewModel(repository: FakeAppStatusRepository) = AppStatusViewModel(
        checkAppStatus = CheckAppStatusUseCase(repository),
        resolveAlert = ResolveAlert(),
        store = store,
        maintenanceSignal = signal,
        clock = clock,
    )

    @Test
    fun startChecksOnce() = runTest {
        val repository = FakeAppStatusRepository()
        val vm = viewModel(repository)
        vm.onEvent(AppStatusEvents.OnAppStarted)
        vm.onEvent(AppStatusEvents.OnAppStarted)
        assertEquals(1, repository.checks)
    }

    @Test
    fun resumeChecksOnlyAfterFiveMinutes() = runTest {
        val repository = FakeAppStatusRepository()
        val vm = viewModel(repository)
        vm.onEvent(AppStatusEvents.OnAppStarted)
        clock.advance(2.minutes)
        vm.onEvent(AppStatusEvents.OnAppResumed)
        assertEquals(1, repository.checks)
        clock.advance(4.minutes)
        vm.onEvent(AppStatusEvents.OnAppResumed)
        assertEquals(2, repository.checks)
    }

    @Test
    fun laterSnoozesTheSoftUpdate() = runTest {
        val vm = viewModel(FakeAppStatusRepository(ResultNet.Success(status(update(UpdateType.SOFT, remindAfterHours = 24)))))
        vm.onEvent(AppStatusEvents.OnAppStarted)
        assertIs<AppAlert.SoftUpdate>(vm.state.value.alert)
        vm.onEvent(AppStatusEvents.OnLaterClicked)
        assertEquals(AppAlert.None, vm.state.value.alert)
        assertEquals(T0 + 24.hours, store.savedSnooze?.until)
        assertEquals(15, store.savedSnooze?.build)
    }

    @Test
    fun laterIsIgnoredForAForceUpdate() = runTest {
        val vm = viewModel(FakeAppStatusRepository(ResultNet.Success(status(update(UpdateType.FORCE)))))
        vm.onEvent(AppStatusEvents.OnAppStarted)
        vm.onEvent(AppStatusEvents.OnLaterClicked)
        assertIs<AppAlert.ForceUpdate>(vm.state.value.alert)
    }

    @Test
    fun updateOpensTheServerStoreUrl() = runTest {
        val vm = viewModel(FakeAppStatusRepository(ResultNet.Success(status(update(UpdateType.FORCE)))))
        vm.onEvent(AppStatusEvents.OnAppStarted)
        vm.actions.test {
            vm.onEvent(AppStatusEvents.OnUpdateClicked)
            assertEquals(AppStatusActions.OpenStore("https://store.test/app"), awaitItem())
        }
    }

    @Test
    fun failedCheckKeepsTheCurrentAlert() = runTest {
        val repository = FakeAppStatusRepository(ResultNet.Success(status(update(UpdateType.FORCE))))
        val vm = viewModel(repository)
        vm.onEvent(AppStatusEvents.OnAppStarted)
        repository.result = ResultNet.Error(NetworkError.NoInternet())
        vm.onEvent(AppStatusEvents.OnRetryClicked)
        assertIs<AppAlert.ForceUpdate>(vm.state.value.alert)
    }

    @Test
    fun maintenanceSignalTriggersACheck() = runTest {
        val repository = FakeAppStatusRepository()
        viewModel(repository)
        signal.notifyMaintenance()
        assertEquals(1, repository.checks)
    }
}
