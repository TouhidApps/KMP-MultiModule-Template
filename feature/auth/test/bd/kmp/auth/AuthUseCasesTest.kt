package bd.kmp.auth

import bd.kmp.auth.domain.AuthValidator
import bd.kmp.auth.domain.model.AuthError
import bd.kmp.auth.domain.model.AuthField
import bd.kmp.auth.domain.model.SocialProvider
import bd.kmp.auth.domain.usecase.RegisterUseCase
import bd.kmp.auth.domain.usecase.SendCodeUseCase
import bd.kmp.auth.domain.usecase.SignInUseCase
import bd.kmp.auth.domain.usecase.SocialSignInUseCase
import bd.kmp.auth.domain.usecase.VerifyCodeUseCase
import bd.kmp.auth.fake.FakeAuthRepository
import bd.kmp.auth.fake.FakeSocialSignIn
import bd.kmp.auth.fake.sampleUser
import bd.kmp.common.error.UiError
import bd.kmp.network.ResultNet
import kotlinx.coroutines.test.runTest
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertTrue

class AuthUseCasesTest {

    private val repository = FakeAuthRepository()

    @Test
    fun validatorRules() {
        assertTrue(AuthValidator.isEmail("a.b@example.co"))
        assertFalse(AuthValidator.isEmail("a@b"))
        assertFalse(AuthValidator.isEmail("a b@example.com"))
        assertTrue(AuthValidator.isPassword("12345678"))
        assertFalse(AuthValidator.isPassword("1234567"))
        assertFalse(AuthValidator.isPassword("x".repeat(129)))
        assertTrue(AuthValidator.isCode("012345"))
        assertFalse(AuthValidator.isCode("12345a"))
    }

    @Test
    fun signInTrimsTheEmailAndChecksFieldsBeforeCallingTheServer() = runTest {
        val signIn = SignInUseCase(repository)

        assertEquals(ResultNet.Error(AuthError.InvalidField(AuthField.Email)), signIn("nope", "password1"))
        assertEquals(ResultNet.Error(AuthError.InvalidField(AuthField.Password)), signIn("sam@example.com", "short"))
        assertEquals(emptyList(), repository.calls)

        assertEquals(ResultNet.Success(sampleUser), signIn("  sam@example.com ", "password1"))
        assertEquals(listOf("signIn sam@example.com"), repository.calls)
    }

    @Test
    fun signUpNeedsTheTermsThenRecordsTheConsent() = runTest {
        val register = RegisterUseCase(repository)

        val refused = register("sam@example.com", "password1", name = "", acceptedTerms = false)
        assertEquals(ResultNet.Error(AuthError.InvalidField(AuthField.Terms)), refused)
        assertEquals(emptyList(), repository.calls)

        val result = register("sam@example.com", "password1", name = " ", acceptedTerms = true)
        assertEquals(ResultNet.Success(sampleUser), result)
        assertEquals(listOf("register sam@example.com -", "accept"), repository.calls)
    }

    @Test
    fun aFailedConsentDoesNotUndoTheNewAccount() = runTest {
        repository.acceptResult = ResultNet.Error(AuthError.Network(UiError.Offline))

        val result = RegisterUseCase(repository)("sam@example.com", "password1", name = "Sam", acceptedTerms = true)

        assertEquals(ResultNet.Success(sampleUser), result)
    }

    @Test
    fun noConsentIsSentWhenSignUpFails() = runTest {
        repository.userResult = ResultNet.Error(AuthError.SignUpClosed)

        val result = RegisterUseCase(repository)("sam@example.com", "password1", name = null, acceptedTerms = true)

        assertEquals(ResultNet.Error(AuthError.SignUpClosed), result)
        assertEquals(listOf("register sam@example.com -"), repository.calls)
    }

    @Test
    fun codesAreCheckedBeforeSending() = runTest {
        assertEquals(ResultNet.Error(AuthError.InvalidField(AuthField.Email)), SendCodeUseCase(repository)("x"))
        assertEquals(
            ResultNet.Error(AuthError.InvalidField(AuthField.Code)),
            VerifyCodeUseCase(repository)("sam@example.com", "12"),
        )
        assertEquals(ResultNet.Success(sampleUser), VerifyCodeUseCase(repository)("sam@example.com", " 123456 "))
        assertEquals(listOf("verify sam@example.com 123456"), repository.calls)
    }

    @Test
    fun socialSignInSendsTheProvidersTokenAndACancelIsNotAnError() = runTest {
        val social = FakeSocialSignIn(available = setOf(SocialProvider.Google))
        val useCase = SocialSignInUseCase(repository, social)

        assertEquals(listOf(SocialProvider.Google), useCase.availableProviders())
        assertEquals(ResultNet.Success(sampleUser), useCase(SocialProvider.Google))
        assertEquals(listOf("social Google id-token"), repository.calls)

        social.credential = null
        assertEquals(ResultNet.Success(null), useCase(SocialProvider.Google))
    }
}
