package bd.kmp.user.domain.usecase

import bd.kmp.network.ResultNet
import bd.kmp.user.domain.UserValidator
import bd.kmp.user.domain.model.Profile
import bd.kmp.user.domain.model.UserError
import bd.kmp.user.domain.model.UserField
import bd.kmp.user.domain.repository.UserRepository

/** Moves the account to [email] with the code that was sent there. */
class ChangeEmailUseCase(private val repository: UserRepository) {
    suspend operator fun invoke(email: String, code: String): ResultNet<Profile, UserError> {
        val cleanCode = code.trim()
        if (!UserValidator.isValidCode(cleanCode)) return ResultNet.Error(UserError.InvalidField(UserField.Code))
        return repository.changeEmail(email.trim(), cleanCode)
    }
}
