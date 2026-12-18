package bd.kmp.notice

import bd.kmp.common.error.UiError
import bd.kmp.network.NetworkError
import bd.kmp.network.ResultNet
import bd.kmp.notice.domain.model.BannerLink
import bd.kmp.notice.domain.model.BannerPlacement
import bd.kmp.notice.domain.model.NoticeSeverity
import bd.kmp.notice.domain.usecase.DismissNoticeUseCase
import bd.kmp.notice.domain.usecase.GetBannersUseCase
import bd.kmp.notice.domain.usecase.GetHomeNoticeUseCase
import bd.kmp.notice.domain.usecase.GetNoticeUseCase
import bd.kmp.notice.domain.usecase.GetNoticesUseCase
import bd.kmp.notice.domain.usecase.ReportBannerClickUseCase
import bd.kmp.notice.fake.FakeBannerRepository
import bd.kmp.notice.fake.FakeDismissedNotices
import bd.kmp.notice.fake.FakeNoticeRepository
import bd.kmp.notice.fake.banner
import bd.kmp.notice.fake.notice
import bd.kmp.notice.presentation.banner.BannerSlotActions
import bd.kmp.notice.presentation.banner.BannerSlotEvents
import bd.kmp.notice.presentation.banner.BannerSlotViewModel
import bd.kmp.notice.presentation.card.NoticeCardEvents
import bd.kmp.notice.presentation.card.NoticeCardViewModel
import bd.kmp.notice.presentation.details.NoticeDetailsViewModel
import bd.kmp.notice.presentation.list.NoticeListEvents
import bd.kmp.notice.presentation.list.NoticeListViewModel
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
import kotlin.test.assertNull
import kotlin.test.assertTrue

@OptIn(ExperimentalCoroutinesApi::class)
class NoticeViewModelsTest {

    private val dispatcher = StandardTestDispatcher()

    @BeforeTest
    fun setUp() = Dispatchers.setMain(dispatcher)

    @AfterTest
    fun tearDown() = Dispatchers.resetMain()

    private fun cardViewModel(repository: FakeNoticeRepository, dismissed: FakeDismissedNotices) =
        NoticeCardViewModel(GetHomeNoticeUseCase(repository, dismissed), DismissNoticeUseCase(dismissed))

    @Test
    fun homeShowsTheFirstNoticeNotClosed() = runTest(dispatcher) {
        val repository = FakeNoticeRepository(ResultNet.Success(listOf(notice("n1"), notice("n2"))))
        val vm = cardViewModel(repository, FakeDismissedNotices(setOf("n1")))
        advanceUntilIdle()
        assertEquals("n2", vm.state.value.notice?.id)
    }

    @Test
    fun aNoticeThatCannotBeClosedShowsEvenIfItWasClosedBefore() = runTest(dispatcher) {
        val critical = notice("n1", NoticeSeverity.Critical, dismissible = false)
        val vm = cardViewModel(FakeNoticeRepository(ResultNet.Success(listOf(critical))), FakeDismissedNotices(setOf("n1")))
        advanceUntilIdle()
        assertEquals("n1", vm.state.value.notice?.id)
    }

    @Test
    fun closingANoticeShowsTheNextAndRemembersIt() = runTest(dispatcher) {
        val dismissed = FakeDismissedNotices()
        val vm = cardViewModel(FakeNoticeRepository(ResultNet.Success(listOf(notice("n1"), notice("n2")))), dismissed)
        advanceUntilIdle()

        vm.onEvent(NoticeCardEvents.Close)
        advanceUntilIdle()

        assertEquals("n2", vm.state.value.notice?.id)
        assertEquals(setOf("n1"), dismissed.ids())
    }

    @Test
    fun aFailedRefreshKeepsTheCardAndRefreshAsksAgain() = runTest(dispatcher) {
        val repository = FakeNoticeRepository(ResultNet.Success(listOf(notice("n1"))))
        val vm = cardViewModel(repository, FakeDismissedNotices())
        advanceUntilIdle()
        repository.result = ResultNet.Error(NetworkError.NoInternet())

        vm.onEvent(NoticeCardEvents.Refresh)
        advanceUntilIdle()

        assertEquals(2, repository.calls)
        assertEquals("n1", vm.state.value.notice?.id)
    }

    @Test
    fun theListLoadsAndShowsErrors() = runTest(dispatcher) {
        val repository = FakeNoticeRepository(ResultNet.Error(NetworkError.NoInternet()))
        val vm = NoticeListViewModel(GetNoticesUseCase(repository))
        advanceUntilIdle()
        assertEquals(UiError.Offline, vm.state.value.error)

        repository.result = ResultNet.Success(listOf(notice("n1")))
        vm.onEvent(NoticeListEvents.Load)
        advanceUntilIdle()

        assertNull(vm.state.value.error)
        assertEquals(listOf("n1"), vm.state.value.items.map { it.id })
    }

    @Test
    fun detailsComeFromTheNoticesAlreadyLoaded() = runTest(dispatcher) {
        val repository = FakeNoticeRepository(ResultNet.Success(listOf(notice("n1"))))
        repository.notices()
        val vm = NoticeDetailsViewModel("n1", GetNoticeUseCase(repository))
        advanceUntilIdle()
        assertEquals("n1", vm.state.value.notice?.id)
        assertEquals(1, repository.calls)
    }

    @Test
    fun detailsLoadTheNoticesWhenOpenedFromAPush() = runTest(dispatcher) {
        val repository = FakeNoticeRepository(ResultNet.Success(listOf(notice("n1"))))
        val vm = NoticeDetailsViewModel("n1", GetNoticeUseCase(repository))
        advanceUntilIdle()
        assertEquals("n1", vm.state.value.notice?.id)
    }

    @Test
    fun aNoticeNoLongerLiveSaysItEnded() = runTest(dispatcher) {
        val vm = NoticeDetailsViewModel("gone", GetNoticeUseCase(FakeNoticeRepository(ResultNet.Success(listOf(notice("n1"))))))
        advanceUntilIdle()
        assertTrue(vm.state.value.ended)
        assertNull(vm.state.value.notice)
    }

    @Test
    fun aBannerSlotLoadsItsPlacementAndATapCountsAndOpens() = runTest(dispatcher) {
        val repository = FakeBannerRepository(ResultNet.Success(listOf(banner("b1"), banner("b2", link = null))))
        val vm = BannerSlotViewModel(BannerPlacement.More, GetBannersUseCase(repository), ReportBannerClickUseCase(repository))
        var action: BannerSlotActions? = null
        backgroundScope.launch { action = vm.actions.first() }
        runCurrent()
        advanceUntilIdle()

        vm.onEvent(BannerSlotEvents.Click(vm.state.value.banners.first()))
        runCurrent()
        advanceUntilIdle()

        assertEquals(listOf(BannerPlacement.More), repository.placements)
        assertEquals(2, vm.state.value.banners.size)
        assertEquals(listOf("b1"), repository.clicks)
        assertEquals(BannerSlotActions.Open(BannerLink.Screen("settings")), action)
    }

    @Test
    fun savedNoticesShowAtOnceAndStayWhenOffline() = runTest(dispatcher) {
        val repository = FakeNoticeRepository(ResultNet.Error(NetworkError.NoInternet()), saved = listOf(notice("n1")))

        val list = NoticeListViewModel(GetNoticesUseCase(repository))
        val card = cardViewModel(repository, FakeDismissedNotices())
        advanceUntilIdle()

        assertEquals(listOf("n1"), list.state.value.items.map { it.id })
        assertEquals(UiError.Offline, list.state.value.error)
        assertEquals("n1", card.state.value.notice?.id)
    }

    @Test
    fun savedBannersShowWhenTheRefreshFails() = runTest(dispatcher) {
        val repository = FakeBannerRepository(ResultNet.Error(NetworkError.NoInternet()), saved = listOf(banner("b1")))
        val vm = BannerSlotViewModel(BannerPlacement.HomeTop, GetBannersUseCase(repository), ReportBannerClickUseCase(repository))
        advanceUntilIdle()

        assertEquals(listOf("b1"), vm.state.value.banners.map { it.id })
    }

    @Test
    fun aBannerWithoutALinkDoesNothing() = runTest(dispatcher) {
        val repository = FakeBannerRepository(ResultNet.Success(listOf(banner("b2", link = null))))
        val vm = BannerSlotViewModel(BannerPlacement.HomeTop, GetBannersUseCase(repository), ReportBannerClickUseCase(repository))
        advanceUntilIdle()

        vm.onEvent(BannerSlotEvents.Click(vm.state.value.banners.single()))
        advanceUntilIdle()

        assertTrue(repository.clicks.isEmpty())
    }
}
