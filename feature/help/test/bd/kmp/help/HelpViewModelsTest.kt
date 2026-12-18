package bd.kmp.help

import bd.kmp.common.error.UiError
import bd.kmp.help.domain.model.FeedbackCategory
import bd.kmp.help.domain.model.FeedbackError
import bd.kmp.help.domain.model.FeedbackField
import bd.kmp.help.domain.model.Screenshot
import bd.kmp.help.domain.usecase.GetFaqsUseCase
import bd.kmp.help.domain.usecase.SendFeedbackUseCase
import bd.kmp.help.domain.usecase.ShouldAskEmailUseCase
import bd.kmp.help.fake.FakeFaqRepository
import bd.kmp.help.fake.FakeFeedbackRepository
import bd.kmp.help.fake.faq
import bd.kmp.help.presentation.faq.FaqEvents
import bd.kmp.help.presentation.faq.FaqViewModel
import bd.kmp.help.presentation.feedback.FeedbackEvents
import bd.kmp.help.presentation.feedback.FeedbackViewModel
import bd.kmp.network.NetworkError
import bd.kmp.network.ResultNet
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.ExperimentalCoroutinesApi
import kotlinx.coroutines.test.StandardTestDispatcher
import kotlinx.coroutines.test.advanceUntilIdle
import kotlinx.coroutines.test.resetMain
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
class HelpViewModelsTest {

    private val dispatcher = StandardTestDispatcher()

    @BeforeTest
    fun setUp() = Dispatchers.setMain(dispatcher)

    @AfterTest
    fun tearDown() = Dispatchers.resetMain()

    @Test
    fun faqsLoadAndOpenOneAtATime() = runTest(dispatcher) {
        val vm = FaqViewModel(GetFaqsUseCase(FakeFaqRepository(ResultNet.Success(listOf(faq("f1"), faq("f2"))))))
        advanceUntilIdle()
        assertEquals(listOf("f1", "f2"), vm.state.value.faqs.map { it.id })

        vm.onEvent(FaqEvents.Toggle("f1"))
        vm.onEvent(FaqEvents.Toggle("f2"))
        assertEquals("f2", vm.state.value.openId)
        vm.onEvent(FaqEvents.Toggle("f2"))
        assertNull(vm.state.value.openId)
    }

    @Test
    fun faqsShowAnErrorAndRetry() = runTest(dispatcher) {
        val repository = FakeFaqRepository(ResultNet.Error(NetworkError.NoInternet()))
        val vm = FaqViewModel(GetFaqsUseCase(repository))
        advanceUntilIdle()
        assertEquals(UiError.Offline, vm.state.value.error)

        repository.result = ResultNet.Success(listOf(faq("f1")))
        vm.onEvent(FaqEvents.Load)
        advanceUntilIdle()
        assertNull(vm.state.value.error)
    }

    @Test
    fun savedFaqsShowWhileOfflineAndAFailureKeepsThem() = runTest(dispatcher) {
        val repository = FakeFaqRepository(ResultNet.Error(NetworkError.NoInternet()), saved = listOf(faq("f1")))
        val vm = FaqViewModel(GetFaqsUseCase(repository))
        advanceUntilIdle()

        assertEquals(listOf("f1"), vm.state.value.faqs.map { it.id })
        assertEquals(UiError.Offline, vm.state.value.error)
        assertFalse(vm.state.value.isLoading)
    }

    private fun feedbackViewModel(repository: FakeFeedbackRepository, signedIn: Boolean = false) =
        FeedbackViewModel(SendFeedbackUseCase(repository), ShouldAskEmailUseCase { signedIn })

    private fun FeedbackViewModel.fill() {
        onEvent(FeedbackEvents.CategoryChosen(FeedbackCategory.Question))
        onEvent(FeedbackEvents.MessageChanged("How do I change my photo?"))
    }

    @Test
    fun theEmailIsAskedOnlyWhenSignedOut() = runTest(dispatcher) {
        val signedOut = feedbackViewModel(FakeFeedbackRepository())
        val signedIn = feedbackViewModel(FakeFeedbackRepository(), signedIn = true)
        advanceUntilIdle()
        assertTrue(signedOut.state.value.askEmail)
        assertFalse(signedIn.state.value.askEmail)
    }

    @Test
    fun sendingShowsThanks() = runTest(dispatcher) {
        val repository = FakeFeedbackRepository()
        val vm = feedbackViewModel(repository)
        vm.fill()
        vm.onEvent(FeedbackEvents.ScreenshotPicked(Screenshot("image.jpg", ByteArray(2048))))

        vm.onEvent(FeedbackEvents.Send)
        advanceUntilIdle()

        assertTrue(vm.state.value.sent)
        assertEquals(FeedbackCategory.Question, repository.sent.single().category)
        assertEquals(2048, repository.sent.single().screenshot?.bytes?.size)
    }

    @Test
    fun aWrongFieldIsMarkedAndClearsWhenEdited() = runTest(dispatcher) {
        val vm = feedbackViewModel(FakeFeedbackRepository())
        vm.onEvent(FeedbackEvents.MessageChanged("Hi"))
        vm.onEvent(FeedbackEvents.Send)
        advanceUntilIdle()
        assertEquals(FeedbackField.Category, vm.state.value.fieldError)

        vm.onEvent(FeedbackEvents.CategoryChosen(FeedbackCategory.Other))
        assertNull(vm.state.value.fieldError)
    }

    @Test
    fun aFailedSendKeepsTheText() = runTest(dispatcher) {
        val repository = FakeFeedbackRepository(ResultNet.Error(FeedbackError.Network(UiError.Offline)))
        val vm = feedbackViewModel(repository)
        vm.fill()

        vm.onEvent(FeedbackEvents.Send)
        advanceUntilIdle()

        assertEquals(UiError.Offline, vm.state.value.error)
        assertEquals("How do I change my photo?", vm.state.value.message)
        assertFalse(vm.state.value.sent)
        assertFalse(vm.state.value.isSending)
    }

    @Test
    fun tooManyMessagesIsTold() = runTest(dispatcher) {
        val vm = feedbackViewModel(FakeFeedbackRepository(ResultNet.Error(FeedbackError.TooManyRequests)))
        vm.fill()
        vm.onEvent(FeedbackEvents.Send)
        advanceUntilIdle()
        assertTrue(vm.state.value.tooMany)
    }

    @Test
    fun theScreenshotCanBeRemoved() = runTest(dispatcher) {
        val vm = feedbackViewModel(FakeFeedbackRepository())
        vm.onEvent(FeedbackEvents.ScreenshotPicked(Screenshot("image.jpg", ByteArray(1))))
        vm.onEvent(FeedbackEvents.RemoveScreenshot)
        assertNull(vm.state.value.screenshot)
    }
}
