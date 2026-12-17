package bd.kmp.auth.fake

import bd.kmp.auth.domain.model.AuthError
import bd.kmp.auth.domain.model.AuthUser
import bd.kmp.auth.domain.model.SocialCredential
import bd.kmp.auth.domain.model.SocialProvider
import bd.kmp.auth.domain.repository.AuthRepository
import bd.kmp.network.ResultNet

val sampleUser = AuthUser(id = "u1", email = "sam@example.com", name = "Sam")

/** Records calls; every answer can be set per test. */
class FakeAuthRepository : AuthRepository {
    var userResult: ResultNet<AuthUser, AuthError> = ResultNet.Success(sampleUser)
    var currentUser: ResultNet<AuthUser?, AuthError> = ResultNet.Success(null)
    var sendCodeResult: ResultNet<Unit, AuthError> = ResultNet.Success(Unit)
    var acceptResult: ResultNet<Unit, AuthError> = ResultNet.Success(Unit)

    val calls = mutableListOf<String>()

    override suspend fun signIn(email: String, password: String) = userResult.also { calls += "signIn $email" }

    override suspend fun register(email: String, password: String, name: String?) =
        userResult.also { calls += "register $email ${name ?: "-"}" }

    override suspend fun acceptLegalForSignUp() = acceptResult.also { calls += "accept" }

    override suspend fun sendCode(email: String) = sendCodeResult.also { calls += "sendCode $email" }

    override suspend fun verifyCode(email: String, code: String) = userResult.also { calls += "verify $email $code" }

    override suspend fun signInWith(provider: SocialProvider, credential: SocialCredential) =
        userResult.also { calls += "social $provider ${credential.idToken}" }

    override suspend fun currentUser() = currentUser.also { calls += "me" }

    override suspend fun signOut() {
        calls += "signOut"
    }
}
