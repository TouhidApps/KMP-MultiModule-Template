package bd.kmp.help

import bd.kmp.help.domain.model.Feedback
import bd.kmp.help.domain.model.FeedbackCategory
import bd.kmp.help.domain.model.FeedbackError
import bd.kmp.help.domain.model.FeedbackField
import bd.kmp.help.domain.model.Screenshot
import bd.kmp.help.domain.usecase.SendFeedbackUseCase
import bd.kmp.help.fake.FakeFeedbackRepository
import bd.kmp.network.ResultNet
import kotlinx.coroutines.test.runTest
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertIs
import kotlin.test.assertNull
import kotlin.test.assertTrue

class SendFeedbackUseCaseTest {

    private val repository = FakeFeedbackRepository()
    private val send = SendFeedbackUseCase(repository)

    private fun draft(
        category: FeedbackCategory? = FeedbackCategory.Bug,
        message: String = "The list is empty.",
        email: String = "",
        screenshot: Screenshot? = null,
    ) = SendFeedbackUseCase.Draft(category, message, email, screenshot)

    private suspend fun fieldOf(draft: SendFeedbackUseCase.Draft): FeedbackField? =
        (send(draft) as? ResultNet.Error)?.let { (it.error as? FeedbackError.InvalidField)?.field }

    @Test
    fun sendsTrimmedTextAndNoEmptyEmail() = runTest {
        assertIs<ResultNet.Success<Unit>>(send(draft(message = "  The list is empty.  ", email = "  ")))
        val sent: Feedback = repository.sent.single()
        assertEquals("The list is empty.", sent.message)
        assertNull(sent.email)
        assertEquals(FeedbackCategory.Bug, sent.category)
    }

    @Test
    fun aTopicIsNeeded() = runTest {
        assertEquals(FeedbackField.Category, fieldOf(draft(category = null)))
    }

    @Test
    fun theMessageMustBe5To5000Characters() = runTest {
        assertEquals(FeedbackField.Message, fieldOf(draft(message = " abc ")))
        assertEquals(FeedbackField.Message, fieldOf(draft(message = "x".repeat(5001))))
        assertNull(fieldOf(draft(message = "x".repeat(5000))))
    }

    @Test
    fun anEmailMustLookLikeOne() = runTest {
        assertEquals(FeedbackField.Email, fieldOf(draft(email = "sam")))
        assertEquals(FeedbackField.Email, fieldOf(draft(email = "sam @example.com")))
        assertNull(fieldOf(draft(email = " sam@example.com ")))
        assertEquals("sam@example.com", repository.sent.last().email)
    }

    @Test
    fun aScreenshotMayHaveUpTo5Mb() = runTest {
        val big = Screenshot("s.jpg", ByteArray(Screenshot.MAX_BYTES + 1))
        assertEquals(FeedbackField.Screenshot, fieldOf(draft(screenshot = big)))
        assertNull(fieldOf(draft(screenshot = Screenshot("s.jpg", ByteArray(10)))))
    }

    @Test
    fun nothingIsSentWhenAFieldIsWrong() = runTest {
        fieldOf(draft(message = ""))
        assertTrue(repository.sent.isEmpty())
    }
}
