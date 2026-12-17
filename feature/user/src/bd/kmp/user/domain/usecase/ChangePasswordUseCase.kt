package bd.kmp.user.domain.usecase

import bd.kmp.network.ResultNet
import bd.kmp.user.domain.UserValidator
import bd.kmp.user.domain.model.UserError
import bd.kmp.user.domain.model.UserField
import bd.kmp.user.domain.repository.UserRepository

/** The current password is needed (and sent) only when the account has one. */
class ChangePasswordUseCase(private val repository: UserRepository) {
    suspend operator fun invoke(hasPassword: Boolean, current: String, new: String): ResultNet<Unit, UserError> =
        when {
            hasPassword && current.isBlank() -> ResultNet.Error(UserError.InvalidField(UserField.CurrentPassword))
            !UserValidator.isValidPassword(new) -> ResultNet.Error(UserError.InvalidField(UserField.NewPassword))
            else -> repository.changePassword(current.takeIf { hasPassword }, new)
        }
}
