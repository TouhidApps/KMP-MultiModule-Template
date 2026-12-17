package bd.kmp.auth.domain.usecase

import bd.kmp.auth.domain.AuthValidator
import bd.kmp.auth.domain.model.AuthError
import bd.kmp.auth.domain.model.AuthField
import bd.kmp.auth.domain.model.AuthUser
import bd.kmp.auth.domain.repository.AuthRepository
import bd.kmp.network.ResultNet
import bd.kmp.network.onSuccess

/**
 * Creates the account, then records that the user accepted the Terms and the
 * Privacy policy. If that record fails, the account still exists and the
 * server's legal status asks the user again later, so sign-up still succeeds.
 */
class RegisterUseCase(private val repository: AuthRepository) {
    suspend operator fun invoke(
        email: String,
        password: String,
        name: String?,
        acceptedTerms: Boolean,
    ): ResultNet<AuthUser, AuthError> {
        val trimmed = email.trim()
        val error = when {
            !acceptedTerms -> AuthField.Terms
            !AuthValidator.isEmail(trimmed) -> AuthField.Email
            !AuthValidator.isPassword(password) -> AuthField.Password
            else -> null
        }
        if (error != null) return ResultNet.Error(AuthError.InvalidField(error))
        return repository.register(trimmed, password, name?.trim()?.ifEmpty { null })
            .onSuccess { repository.acceptLegalForSignUp() }
    }
}
