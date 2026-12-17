package bd.kmp.user.domain.usecase

import bd.kmp.network.ResultNet
import bd.kmp.user.domain.UserValidator
import bd.kmp.user.domain.model.UserError
import bd.kmp.user.domain.model.UserField
import bd.kmp.user.domain.repository.UserRepository

/** Confirms with the [password], or with an emailed [code] when the account has none. */
class DeleteAccountUseCase(private val repository: UserRepository) {
    suspend operator fun invoke(password: String?, code: String?): ResultNet<Unit, UserError> {
        val cleanCode = code?.trim()
        return when {
            password != null && password.isBlank() -> ResultNet.Error(UserError.InvalidField(UserField.Password))
            cleanCode != null && !UserValidator.isValidCode(cleanCode) ->
                ResultNet.Error(UserError.InvalidField(UserField.Code))
            else -> repository.deleteAccount(password, cleanCode)
        }
    }
}
