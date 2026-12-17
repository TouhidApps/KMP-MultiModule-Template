package bd.kmp.user.domain.usecase

import bd.kmp.network.ResultNet
import bd.kmp.user.domain.UserValidator
import bd.kmp.user.domain.model.UserError
import bd.kmp.user.domain.model.UserField
import bd.kmp.user.domain.repository.UserRepository

class SendEmailChangeCodeUseCase(private val repository: UserRepository) {
    suspend operator fun invoke(email: String): ResultNet<Unit, UserError> {
        val clean = email.trim()
        if (!UserValidator.isValidEmail(clean)) return ResultNet.Error(UserError.InvalidField(UserField.Email))
        return repository.sendEmailChangeCode(clean)
    }
}
