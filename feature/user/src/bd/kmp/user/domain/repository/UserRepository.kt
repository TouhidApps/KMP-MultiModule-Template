package bd.kmp.user.domain.repository

import bd.kmp.network.ResultNet
import bd.kmp.user.domain.model.PickedPhoto
import bd.kmp.user.domain.model.Profile
import bd.kmp.user.domain.model.UserError

interface UserRepository {
    suspend fun profile(): ResultNet<Profile, UserError>

    /** null clears the name. */
    suspend fun updateName(name: String?): ResultNet<Profile, UserError>
    suspend fun uploadPhoto(photo: PickedPhoto): ResultNet<Profile, UserError>
    suspend fun removePhoto(): ResultNet<Profile, UserError>

    /** [current] is null for an account without a password. Other devices are signed out. */
    suspend fun changePassword(current: String?, new: String): ResultNet<Unit, UserError>

    /** Emails a code to [email], the new address. */
    suspend fun sendEmailChangeCode(email: String): ResultNet<Unit, UserError>
    suspend fun changeEmail(email: String, code: String): ResultNet<Profile, UserError>

    /** Emails a code that confirms deleting an account without a password. */
    suspend fun sendDeleteCode(): ResultNet<Unit, UserError>

    /** Deletes the account with its [password] or an emailed [code], then forgets the tokens. */
    suspend fun deleteAccount(password: String?, code: String?): ResultNet<Unit, UserError>
}
