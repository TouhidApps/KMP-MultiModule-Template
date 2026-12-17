package bd.kmp.auth.fake

import bd.kmp.auth.domain.model.SocialCredential
import bd.kmp.auth.domain.model.SocialProvider
import bd.kmp.auth.domain.SocialSignIn

class FakeSocialSignIn(
    private val available: Set<SocialProvider> = SocialProvider.entries.toSet(),
    var credential: SocialCredential? = SocialCredential(idToken = "id-token", nonce = "n1"),
) : SocialSignIn {
    override fun isAvailable(provider: SocialProvider) = provider in available
    override suspend fun credential(provider: SocialProvider) = credential
}
