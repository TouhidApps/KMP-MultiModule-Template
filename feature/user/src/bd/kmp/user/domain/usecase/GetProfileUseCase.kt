package bd.kmp.user.domain.usecase

import bd.kmp.user.domain.repository.UserRepository

class GetProfileUseCase(private val repository: UserRepository) {
    suspend operator fun invoke() = repository.profile()
}
