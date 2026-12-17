package bd.kmp.auth.domain.usecase

import bd.kmp.auth.domain.repository.AuthRepository

class GetCurrentUserUseCase(private val repository: AuthRepository) {
    suspend operator fun invoke() = repository.currentUser()
}
