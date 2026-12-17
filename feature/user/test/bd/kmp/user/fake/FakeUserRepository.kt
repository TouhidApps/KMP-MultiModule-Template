package bd.kmp.user.fake

import bd.kmp.network.ResultNet
import bd.kmp.user.domain.model.PickedPhoto
import bd.kmp.user.domain.model.Profile
import bd.kmp.user.domain.model.UserError
import bd.kmp.user.domain.repository.UserRepository

val sampleProfile = Profile(
    id = "u1",
    email = "sam@example.com",
    name = "Sam",
    hasPassword = true,
    photoUrl = null,
)

/** Records calls; every answer can be set per test. */
class FakeUserRepository : UserRepository {
    var profile: ResultNet<Profile, UserError> = ResultNet.Success(sampleProfile)
    var unit: ResultNet<Unit, UserError> = ResultNet.Success(Unit)
    val calls = mutableListOf<String>()

    override suspend fun profile() = profile.also { calls += "profile" }

    override suspend fun updateName(name: String?) = profile.also { calls += "name:$name" }

    override suspend fun uploadPhoto(photo: PickedPhoto) = profile.also { calls += "photo:${photo.fileName}" }

    override suspend fun removePhoto() = profile.also { calls += "removePhoto" }

    override suspend fun changePassword(current: String?, new: String) =
        unit.also { calls += "password:$current>$new" }

    override suspend fun sendEmailChangeCode(email: String) = unit.also { calls += "emailCode:$email" }

    override suspend fun changeEmail(email: String, code: String) = profile.also { calls += "email:$email/$code" }

    override suspend fun sendDeleteCode() = unit.also { calls += "deleteCode" }

    override suspend fun deleteAccount(password: String?, code: String?) =
        unit.also { calls += "delete:$password/$code" }
}
