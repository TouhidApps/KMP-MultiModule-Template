package bd.kmp.user.domain.usecase

import bd.kmp.network.ResultNet
import bd.kmp.user.domain.UserValidator
import bd.kmp.user.domain.model.Profile
import bd.kmp.user.domain.model.UserError
import bd.kmp.user.domain.model.UserField
import bd.kmp.user.domain.repository.UserRepository

/** Trims the name; an empty one clears it. */
class UpdateNameUseCase(private val repository: UserRepository) {
    suspend operator fun invoke(name: String): ResultNet<Profile, UserError> {
        val clean = name.trim()
        if (clean.length > UserValidator.NAME_MAX_CHARS) {
            return ResultNet.Error(UserError.InvalidField(UserField.Name))
        }
        return repository.updateName(clean.ifEmpty { null })
    }
}
