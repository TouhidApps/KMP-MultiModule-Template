package bd.kmp.user

import bd.kmp.network.ResultNet
import bd.kmp.user.domain.model.PickedPhoto
import bd.kmp.user.domain.model.UserError
import bd.kmp.user.domain.model.UserField
import bd.kmp.user.domain.usecase.ChangeEmailUseCase
import bd.kmp.user.domain.usecase.ChangePasswordUseCase
import bd.kmp.user.domain.usecase.ChangePhotoUseCase
import bd.kmp.user.domain.usecase.DeleteAccountUseCase
import bd.kmp.user.domain.usecase.SendEmailChangeCodeUseCase
import bd.kmp.user.domain.usecase.UpdateNameUseCase
import bd.kmp.user.fake.FakeUserRepository
import kotlinx.coroutines.test.runTest
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue

class UserUseCasesTest {

    private val repository = FakeUserRepository()

    private fun invalid(field: UserField) = ResultNet.Error(UserError.InvalidField(field))

    @Test
    fun theNameIsTrimmedAndAnEmptyOneClearsIt() = runTest {
        val updateName = UpdateNameUseCase(repository)

        updateName("  Ada L ")
        updateName("   ")

        assertEquals(listOf("name:Ada L", "name:null"), repository.calls)
    }

    @Test
    fun aTooLongNameIsRefusedBeforeAnyCall() = runTest {
        val result = UpdateNameUseCase(repository)("x".repeat(101))

        assertEquals(invalid(UserField.Name), result)
        assertTrue(repository.calls.isEmpty())
    }

    @Test
    fun aPhotoOverFiveMegabytesIsRefusedAndNoPhotoRemovesIt() = runTest {
        val changePhoto = ChangePhotoUseCase(repository)

        val tooLarge = changePhoto(PickedPhoto("big.jpg", ByteArray(5 * 1024 * 1024 + 1)))
        changePhoto(PickedPhoto("me.jpg", ByteArray(10)))
        changePhoto(null)

        assertEquals(invalid(UserField.Photo), tooLarge)
        assertEquals(listOf("photo:me.jpg", "removePhoto"), repository.calls)
    }

    @Test
    fun aNewPasswordNeedsTheCurrentOneOnlyWhenTheAccountHasOne() = runTest {
        val changePassword = ChangePasswordUseCase(repository)

        val noCurrent = changePassword(hasPassword = true, current = " ", new = "new password 2")
        val short = changePassword(hasPassword = true, current = "old password", new = "short")
        changePassword(hasPassword = true, current = "old password", new = "new password 2")
        changePassword(hasPassword = false, current = "ignored", new = "first password")

        assertEquals(invalid(UserField.CurrentPassword), noCurrent)
        assertEquals(invalid(UserField.NewPassword), short)
        assertEquals(
            listOf("password:old password>new password 2", "password:null>first password"),
            repository.calls,
        )
    }

    @Test
    fun theNewEmailAndItsCodeAreCheckedFirst() = runTest {
        val sendCode = SendEmailChangeCodeUseCase(repository)
        val changeEmail = ChangeEmailUseCase(repository)

        val badEmail = sendCode("not an email")
        sendCode(" New@Example.com ")
        val badCode = changeEmail("new@example.com", "12")
        changeEmail(" new@example.com", " 123456 ")

        assertEquals(invalid(UserField.Email), badEmail)
        assertEquals(invalid(UserField.Code), badCode)
        assertEquals(listOf("emailCode:New@Example.com", "email:new@example.com/123456"), repository.calls)
    }

    @Test
    fun deletingNeedsThePasswordOrAValidCode() = runTest {
        val deleteAccount = DeleteAccountUseCase(repository)

        val noPassword = deleteAccount(password = "", code = null)
        val badCode = deleteAccount(password = null, code = "abc")
        deleteAccount(password = "app password 1", code = null)
        deleteAccount(password = null, code = "123456")

        assertEquals(invalid(UserField.Password), noPassword)
        assertEquals(invalid(UserField.Code), badCode)
        assertEquals(listOf("delete:app password 1/null", "delete:null/123456"), repository.calls)
    }
}
