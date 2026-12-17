package bd.kmp.auth.domain.usecase

import bd.kmp.auth.domain.AuthValidator
import bd.kmp.auth.domain.model.AuthError
import bd.kmp.auth.domain.model.AuthField
import bd.kmp.auth.domain.repository.AuthRepository
import bd.kmp.network.ResultNet

/** Emails a 6-digit sign-in code. Also the "forgot password" path. */
class SendCodeUseCase(private val repository: AuthRepository) {
    suspend operator fun invoke(email: String): ResultNet<Unit, AuthError> {
        val trimmed = email.trim()
        if (!AuthValidator.isEmail(trimmed)) return ResultNet.Error(AuthError.InvalidField(AuthField.Email))
        return repository.sendCode(trimmed)
    }
}
