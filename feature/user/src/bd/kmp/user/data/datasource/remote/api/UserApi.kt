package bd.kmp.user.data.datasource.remote.api

import bd.kmp.user.data.datasource.remote.dto.ChangeEmailRequestDto
import bd.kmp.user.data.datasource.remote.dto.DeleteRequestDto
import bd.kmp.user.data.datasource.remote.dto.EmailCodeRequestDto
import bd.kmp.user.data.datasource.remote.dto.NameRequestDto
import bd.kmp.user.data.datasource.remote.dto.PasswordRequestDto
import bd.kmp.user.data.datasource.remote.dto.ProfileDto

/** The `api/v1/me` endpoints, with the signed-in user's bearer token. Throws on failure. */
interface UserApi {
    suspend fun profile(): ProfileDto
    suspend fun updateName(body: NameRequestDto): ProfileDto
    suspend fun uploadPhoto(fileName: String, bytes: ByteArray): ProfileDto
    suspend fun removePhoto(): ProfileDto
    suspend fun changePassword(body: PasswordRequestDto)
    suspend fun sendEmailChangeCode(body: EmailCodeRequestDto)
    suspend fun changeEmail(body: ChangeEmailRequestDto): ProfileDto
    suspend fun sendDeleteCode()
    suspend fun deleteAccount(body: DeleteRequestDto)
}
