package bd.kmp.auth.domain.usecase

import bd.kmp.auth.domain.SocialSignIn
import bd.kmp.auth.domain.model.AuthError
import bd.kmp.auth.domain.model.AuthUser
import bd.kmp.auth.domain.model.SocialProvider
import bd.kmp.auth.domain.repository.AuthRepository
import bd.kmp.network.ResultNet

class SocialSignInUseCase(
    private val repository: AuthRepository,
    private val socialSignIn: SocialSignIn,
) {
    fun availableProviders(): List<SocialProvider> = SocialProvider.entries.filter(socialSignIn::isAvailable)

    /** Success(null) when the user closed the provider's sheet. */
    suspend operator fun invoke(provider: SocialProvider): ResultNet<AuthUser?, AuthError> {
        val credential = socialSignIn.credential(provider) ?: return ResultNet.Success(null)
        return repository.signInWith(provider, credential)
    }
}
