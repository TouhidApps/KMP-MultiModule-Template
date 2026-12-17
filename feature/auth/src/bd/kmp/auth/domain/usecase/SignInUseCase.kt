package bd.kmp.auth.domain.usecase

import bd.kmp.auth.domain.AuthValidator
import bd.kmp.auth.domain.model.AuthError
import bd.kmp.auth.domain.model.AuthField
import bd.kmp.auth.domain.model.AuthUser
import bd.kmp.auth.domain.repository.AuthRepository
import bd.kmp.network.ResultNet

class SignInUseCase(private val repository: AuthRepository) {
    suspend operator fun invoke(email: String, password: String): ResultNet<AuthUser, AuthError> {
        val trimmed = email.trim()
        return when {
            !AuthValidator.isEmail(trimmed) -> ResultNet.Error(AuthError.InvalidField(AuthField.Email))
            !AuthValidator.isPassword(password) -> ResultNet.Error(AuthError.InvalidField(AuthField.Password))
            else -> repository.signIn(trimmed, password)
        }
    }
}
