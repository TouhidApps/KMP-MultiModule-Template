package bd.kmp.user

import bd.kmp.network.ResultNet
import bd.kmp.user.domain.model.PickedPhoto
import bd.kmp.user.domain.model.UserError
import bd.kmp.user.domain.model.UserField
import bd.kmp.user.domain.usecase.ChangeEmailUseCase
import bd.kmp.user.domain.usecase.ChangePasswordUseCase
import bd.kmp.user.domain.usecase.ChangePhotoUseCase
import bd.kmp.user.domain.usecase.DeleteAccountUseCase
import bd.kmp.user.domain.usecase.GetProfileUseCase
import bd.kmp.user.domain.usecase.SendDeleteCodeUseCase
import bd.kmp.user.domain.usecase.SendEmailChangeCodeUseCase
import bd.kmp.user.domain.usecase.UpdateNameUseCase
import bd.kmp.user.fake.FakeUserRepository
import bd.kmp.user.fake.sampleProfile
import bd.kmp.user.presentation.deleteaccount.DeleteAccountEvents
import bd.kmp.user.presentation.deleteaccount.DeleteAccountViewModel
import bd.kmp.user.presentation.email.ChangeEmailEvents
import bd.kmp.user.presentation.email.ChangeEmailViewModel
import bd.kmp.user.presentation.password.ChangePasswordEvents
import bd.kmp.user.presentation.password.ChangePasswordViewModel
import bd.kmp.user.presentation.profile.ProfileEvents
import bd.kmp.user.presentation.profile.ProfileViewModel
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
class UserViewModelsTest {

    private val dispatcher = StandardTestDispatcher()
    private val repository = FakeUserRepository()

    @BeforeTest fun setUp() = Dispatchers.setMain(dispatcher)
    @AfterTest fun tearDown() = Dispatchers.resetMain()

    private fun profileViewModel() = ProfileViewModel(
        getProfile = GetProfileUseCase(repository),
        updateName = UpdateNameUseCase(repository),
        changePhoto = ChangePhotoUseCase(repository),
    )

    @Test
    fun theProfileLoadsWhenTheScreenOpens() = runTest(dispatcher) {
        val viewModel = profileViewModel()

        viewModel.onEvent(ProfileEvents.Load)
        advanceUntilIdle()

        assertEquals(sampleProfile, viewModel.state.value.profile)
        assertFalse(viewModel.state.value.isLoading)
    }

    @Test
    fun aSignedOutVisitorIsAskedToSignIn() = runTest(dispatcher) {
        repository.profile = ResultNet.Error(UserError.NotSignedIn)
        val viewModel = profileViewModel()

        viewModel.onEvent(ProfileEvents.Load)
        advanceUntilIdle()

        assertTrue(viewModel.state.value.notSignedIn)
        assertNull(viewModel.state.value.profile)
    }

    @Test
    fun aFailedLoadCanBeRetried() = runTest(dispatcher) {
        repository.profile = ResultNet.Error(UserError.Network(bd.kmp.common.error.UiError.Offline))
        val viewModel = profileViewModel()
        viewModel.onEvent(ProfileEvents.Load)
        advanceUntilIdle()
        val failed = viewModel.state.value.loadError

        repository.profile = ResultNet.Success(sampleProfile)
        viewModel.onEvent(ProfileEvents.Load)
        advanceUntilIdle()

        assertEquals(UserError.Network(bd.kmp.common.error.UiError.Offline), failed)
        assertNull(viewModel.state.value.loadError)
        assertEquals(sampleProfile, viewModel.state.value.profile)
    }

    @Test
    fun theNameIsEditedInPlace() = runTest(dispatcher) {
        val viewModel = profileViewModel()
        viewModel.onEvent(ProfileEvents.Load)
        advanceUntilIdle()

        viewModel.onEvent(ProfileEvents.EditName)
        val draft = viewModel.state.value.nameDraft
        viewModel.onEvent(ProfileEvents.NameChanged("x".repeat(101)))
        viewModel.onEvent(ProfileEvents.SaveName)
        advanceUntilIdle()
        val tooLong = viewModel.state.value.error
        repository.profile = ResultNet.Success(sampleProfile.copy(name = "Sam K"))
        viewModel.onEvent(ProfileEvents.NameChanged("Sam K"))
        viewModel.onEvent(ProfileEvents.SaveName)
        advanceUntilIdle()

        assertEquals("Sam", draft)
        assertEquals(UserError.InvalidField(UserField.Name), tooLong)
        assertFalse(viewModel.state.value.isEditingName)
        assertEquals("Sam K", viewModel.state.value.profile?.name)
        assertEquals("name:Sam K", repository.calls.last())
    }

    @Test
    fun aPickedPhotoIsUploadedAndCanBeRemoved() = runTest(dispatcher) {
        val viewModel = profileViewModel()
        viewModel.onEvent(ProfileEvents.Load)
        advanceUntilIdle()
        repository.profile = ResultNet.Success(sampleProfile.copy(photoUrl = "https://x/files/public/a.jpg"))

        viewModel.onEvent(ProfileEvents.PhotoPicked(PickedPhoto("me.jpg", byteArrayOf(1))))
        advanceUntilIdle()
        val withPhoto = viewModel.state.value.profile?.photoUrl
        repository.profile = ResultNet.Success(sampleProfile)
        viewModel.onEvent(ProfileEvents.RemovePhoto)
        advanceUntilIdle()

        assertEquals("https://x/files/public/a.jpg", withPhoto)
        assertNull(viewModel.state.value.profile?.photoUrl)
        assertFalse(viewModel.state.value.isSaving)
    }

    @Test
    fun aRefusedPhotoKeepsTheOldOneAndSaysWhy() = runTest(dispatcher) {
        val viewModel = profileViewModel()
        viewModel.onEvent(ProfileEvents.Load)
        advanceUntilIdle()
        repository.profile = ResultNet.Error(UserError.InvalidField(UserField.Photo))

        viewModel.onEvent(ProfileEvents.PhotoPicked(PickedPhoto("doc.pdf", byteArrayOf(1))))
        advanceUntilIdle()

        assertEquals(sampleProfile, viewModel.state.value.profile)
        assertEquals(UserError.InvalidField(UserField.Photo), viewModel.state.value.error)
    }

    @Test
    fun changingThePasswordShowsDoneOrTheWrongField() = runTest(dispatcher) {
        val viewModel = ChangePasswordViewModel(hasPassword = true, changePassword = ChangePasswordUseCase(repository))

        viewModel.onEvent(ChangePasswordEvents.CurrentChanged("old password"))
        viewModel.onEvent(ChangePasswordEvents.NewChanged("short"))
        viewModel.onEvent(ChangePasswordEvents.Submit)
        advanceUntilIdle()
        val short = viewModel.state.value.error
        viewModel.onEvent(ChangePasswordEvents.NewChanged("new password 2"))
        viewModel.onEvent(ChangePasswordEvents.Submit)
        advanceUntilIdle()

        assertEquals(UserError.InvalidField(UserField.NewPassword), short)
        assertTrue(viewModel.state.value.isDone)
        assertEquals("", viewModel.state.value.current)
        assertEquals("password:old password>new password 2", repository.calls.last())
    }

    @Test
    fun theEmailChangesInTwoSteps() = runTest(dispatcher) {
        val viewModel = ChangeEmailViewModel(
            sendCode = SendEmailChangeCodeUseCase(repository),
            changeEmail = ChangeEmailUseCase(repository),
        )

        viewModel.onEvent(ChangeEmailEvents.EmailChanged("new@example.com"))
        viewModel.onEvent(ChangeEmailEvents.SendCode)
        advanceUntilIdle()
        val codeSent = viewModel.state.value.codeSent
        viewModel.onEvent(ChangeEmailEvents.CodeChanged("123456"))
        viewModel.onEvent(ChangeEmailEvents.Confirm)
        advanceUntilIdle()

        assertTrue(codeSent)
        assertTrue(viewModel.state.value.isDone)
        assertEquals(listOf("emailCode:new@example.com", "email:new@example.com/123456"), repository.calls)
    }

    @Test
    fun anotherEmailCanBeChosenAfterTheCodeWasSent() = runTest(dispatcher) {
        val viewModel = ChangeEmailViewModel(SendEmailChangeCodeUseCase(repository), ChangeEmailUseCase(repository))
        viewModel.onEvent(ChangeEmailEvents.EmailChanged("new@example.com"))
        viewModel.onEvent(ChangeEmailEvents.SendCode)
        advanceUntilIdle()

        viewModel.onEvent(ChangeEmailEvents.CodeChanged("12"))
        viewModel.onEvent(ChangeEmailEvents.UseAnotherEmail)

        assertFalse(viewModel.state.value.codeSent)
        assertEquals("", viewModel.state.value.code)
    }

    @Test
    fun anAccountWithAPasswordIsDeletedWithIt() = runTest(dispatcher) {
        val viewModel = deleteViewModel(hasPassword = true)

        viewModel.onEvent(DeleteAccountEvents.PasswordChanged("app password 1"))
        viewModel.onEvent(DeleteAccountEvents.Delete)
        advanceUntilIdle()

        assertTrue(viewModel.state.value.isDone)
        assertEquals(listOf("delete:app password 1/null"), repository.calls)
    }

    @Test
    fun aCodeOnlyAccountIsDeletedWithAnEmailedCode() = runTest(dispatcher) {
        val viewModel = deleteViewModel(hasPassword = false)

        viewModel.onEvent(DeleteAccountEvents.SendCode)
        advanceUntilIdle()
        val codeSent = viewModel.state.value.codeSent
        viewModel.onEvent(DeleteAccountEvents.CodeChanged("123456"))
        viewModel.onEvent(DeleteAccountEvents.Delete)
        advanceUntilIdle()

        assertTrue(codeSent)
        assertTrue(viewModel.state.value.isDone)
        assertEquals(listOf("deleteCode", "delete:null/123456"), repository.calls)
    }

    @Test
    fun aWrongPasswordDoesNotDelete() = runTest(dispatcher) {
        repository.unit = ResultNet.Error(UserError.InvalidField(UserField.Password))
        val viewModel = deleteViewModel(hasPassword = true)

        viewModel.onEvent(DeleteAccountEvents.PasswordChanged("nope"))
        viewModel.onEvent(DeleteAccountEvents.Delete)
        advanceUntilIdle()

        assertFalse(viewModel.state.value.isDone)
        assertEquals(UserError.InvalidField(UserField.Password), viewModel.state.value.error)
    }

    private fun deleteViewModel(hasPassword: Boolean) = DeleteAccountViewModel(
        hasPassword = hasPassword,
        sendCode = SendDeleteCodeUseCase(repository),
        deleteAccount = DeleteAccountUseCase(repository),
    )
}
