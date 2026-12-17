package bd.kmp.auth.domain.usecase

import bd.kmp.auth.domain.AuthValidator
import bd.kmp.auth.domain.model.AuthError
import bd.kmp.auth.domain.model.AuthField
import bd.kmp.auth.domain.model.AuthUser
import bd.kmp.auth.domain.repository.AuthRepository
import bd.kmp.network.ResultNet

class VerifyCodeUseCase(private val repository: AuthRepository) {
    suspend operator fun invoke(email: String, code: String): ResultNet<AuthUser, AuthError> {
        val trimmedEmail = email.trim()
        val trimmedCode = code.trim()
        return when {
            !AuthValidator.isEmail(trimmedEmail) -> ResultNet.Error(AuthError.InvalidField(AuthField.Email))
            !AuthValidator.isCode(trimmedCode) -> ResultNet.Error(AuthError.InvalidField(AuthField.Code))
            else -> repository.verifyCode(trimmedEmail, trimmedCode)
        }
    }
}
