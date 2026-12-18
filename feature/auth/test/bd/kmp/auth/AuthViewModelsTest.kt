package bd.kmp.auth

import app.cash.turbine.test
import bd.kmp.auth.domain.model.AuthError
import bd.kmp.auth.domain.model.AuthField
import bd.kmp.auth.domain.model.SocialProvider
import bd.kmp.auth.domain.usecase.GetCurrentUserUseCase
import bd.kmp.auth.domain.usecase.RegisterUseCase
import bd.kmp.auth.domain.usecase.SendCodeUseCase
import bd.kmp.auth.domain.usecase.SignInUseCase
import bd.kmp.auth.domain.usecase.SignOutUseCase
import bd.kmp.auth.domain.usecase.SocialSignInUseCase
import bd.kmp.auth.domain.usecase.VerifyCodeUseCase
import bd.kmp.auth.fake.FakeAuthRepository
import bd.kmp.auth.fake.FakeRemoteConfig
import bd.kmp.auth.fake.FakeSocialSignIn
import bd.kmp.auth.fake.sampleUser
import bd.kmp.auth.presentation.code.EmailCodeActions
import bd.kmp.auth.presentation.code.EmailCodeEvents
import bd.kmp.auth.presentation.code.EmailCodeViewModel
import bd.kmp.auth.presentation.signin.SignInActions
import bd.kmp.auth.presentation.signin.SignInEvents
import bd.kmp.auth.presentation.signin.SignInViewModel
import bd.kmp.auth.presentation.signup.SignUpActions
import bd.kmp.auth.presentation.signup.SignUpEvents
import bd.kmp.auth.presentation.signup.SignUpViewModel
import bd.kmp.common.config.RemoteConfigValues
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
class AuthViewModelsTest {

    private val dispatcher = StandardTestDispatcher()
    private val repository = FakeAuthRepository()
    private val social = FakeSocialSignIn(available = setOf(SocialProvider.Google))
    private val remoteConfig = FakeRemoteConfig()

    @BeforeTest fun setUp() = Dispatchers.setMain(dispatcher)
    @AfterTest fun tearDown() = Dispatchers.resetMain()

    private fun signInViewModel() = SignInViewModel(
        signIn = SignInUseCase(repository),
        socialSignIn = SocialSignInUseCase(repository, social),
        getCurrentUser = GetCurrentUserUseCase(repository),
        signOut = SignOutUseCase(repository),
        remoteConfig = remoteConfig,
    )

    @Test
    fun createAccountIsOfferedUntilTheSignUpSwitchIsTurnedOff() = runTest(dispatcher) {
        val vm = signInViewModel()
        advanceUntilIdle()
        assertTrue(vm.state.value.canSignUp)

        remoteConfig.values.value = RemoteConfigValues(features = mapOf("users.sign_up" to false))
        advanceUntilIdle()
        assertFalse(vm.state.value.canSignUp)

        remoteConfig.values.value = RemoteConfigValues(features = mapOf("users.sign_up" to true))
        advanceUntilIdle()
        assertTrue(vm.state.value.canSignUp)
    }

    @Test
    fun signInScreenShowsTheSignedInUserAndTheProviders() = runTest(dispatcher) {
        repository.currentUser = ResultNet.Success(sampleUser)

        val vm = signInViewModel()
        advanceUntilIdle()

        assertEquals(sampleUser, vm.state.value.user)
        assertFalse(vm.state.value.isCheckingSession)
        assertEquals(listOf(SocialProvider.Google), vm.state.value.providers)
    }

    @Test
    fun signingInEmitsSignedIn() = runTest(dispatcher) {
        val vm = signInViewModel()
        advanceUntilIdle()

        vm.actions.test {
            vm.onEvent(SignInEvents.EmailChanged("sam@example.com"))
            vm.onEvent(SignInEvents.PasswordChanged("password1"))
            vm.onEvent(SignInEvents.Submit)
            advanceUntilIdle()
            assertEquals(SignInActions.SignedIn, awaitItem())
        }
        assertEquals(sampleUser, vm.state.value.user)
        assertEquals("", vm.state.value.password)
    }

    @Test
    fun aWrongPasswordShowsTheErrorUntilTheUserTypes() = runTest(dispatcher) {
        repository.userResult = ResultNet.Error(AuthError.InvalidCredentials)
        val vm = signInViewModel()
        vm.onEvent(SignInEvents.EmailChanged("sam@example.com"))
        vm.onEvent(SignInEvents.PasswordChanged("password1"))

        vm.onEvent(SignInEvents.Submit)
        advanceUntilIdle()
        assertEquals(AuthError.InvalidCredentials, vm.state.value.error)
        assertFalse(vm.state.value.isLoading)

        vm.onEvent(SignInEvents.PasswordChanged("password2"))
        assertNull(vm.state.value.error)
    }

    @Test
    fun aProviderTheServerTurnedOffIsHidden() = runTest(dispatcher) {
        repository.userResult = ResultNet.Error(AuthError.ProviderDisabled)
        val vm = signInViewModel()
        advanceUntilIdle()

        vm.onEvent(SignInEvents.SignInWith(SocialProvider.Google))
        advanceUntilIdle()

        assertEquals(emptyList(), vm.state.value.providers)
    }

    @Test
    fun signOutClearsTheUser() = runTest(dispatcher) {
        repository.currentUser = ResultNet.Success(sampleUser)
        val vm = signInViewModel()
        advanceUntilIdle()

        vm.onEvent(SignInEvents.SignOut)
        advanceUntilIdle()

        assertNull(vm.state.value.user)
        assertTrue("signOut" in repository.calls)
    }

    @Test
    fun signUpNeedsTheCheckboxThenSignsIn() = runTest(dispatcher) {
        val vm = SignUpViewModel(RegisterUseCase(repository))
        vm.onEvent(SignUpEvents.EmailChanged("sam@example.com"))
        vm.onEvent(SignUpEvents.PasswordChanged("password1"))

        vm.onEvent(SignUpEvents.Submit)
        advanceUntilIdle()
        assertEquals(AuthError.InvalidField(AuthField.Terms), vm.state.value.error)

        vm.actions.test {
            vm.onEvent(SignUpEvents.TermsChanged(true))
            vm.onEvent(SignUpEvents.Submit)
            advanceUntilIdle()
            assertEquals(SignUpActions.SignedIn, awaitItem())
        }
        assertEquals(listOf("register sam@example.com -", "accept"), repository.calls)
    }

    @Test
    fun emailCodeSendsThenVerifies() = runTest(dispatcher) {
        val vm = EmailCodeViewModel(initialEmail = "sam@example.com", SendCodeUseCase(repository), VerifyCodeUseCase(repository))
        assertEquals("sam@example.com", vm.state.value.email)

        vm.onEvent(EmailCodeEvents.SendCode)
        advanceUntilIdle()
        assertTrue(vm.state.value.codeSent)

        vm.actions.test {
            vm.onEvent(EmailCodeEvents.CodeChanged("123456"))
            vm.onEvent(EmailCodeEvents.Verify)
            advanceUntilIdle()
            assertEquals(EmailCodeActions.SignedIn, awaitItem())
        }
        assertEquals(listOf("sendCode sam@example.com", "verify sam@example.com 123456"), repository.calls)
    }

    @Test
    fun changingTheEmailStartsOver() = runTest(dispatcher) {
        val vm = EmailCodeViewModel(initialEmail = "sam@example.com", SendCodeUseCase(repository), VerifyCodeUseCase(repository))
        vm.onEvent(EmailCodeEvents.SendCode)
        advanceUntilIdle()
        vm.onEvent(EmailCodeEvents.CodeChanged("12"))

        vm.onEvent(EmailCodeEvents.ChangeEmail)

        assertFalse(vm.state.value.codeSent)
        assertEquals("", vm.state.value.code)
    }

    @Test
    fun theCodeFieldKeepsOnlySixDigits() = runTest(dispatcher) {
        val vm = EmailCodeViewModel(initialEmail = "", SendCodeUseCase(repository), VerifyCodeUseCase(repository))

        vm.onEvent(EmailCodeEvents.CodeChanged("12 34-5678"))

        assertEquals("123456", vm.state.value.code)
    }
}
