package bd.kmp.user.data.datasource.remote.api

import bd.kmp.network.ApiEnvelope
import bd.kmp.network.requireData
import bd.kmp.user.data.datasource.remote.dto.ChangeEmailRequestDto
import bd.kmp.user.data.datasource.remote.dto.DeleteRequestDto
import bd.kmp.user.data.datasource.remote.dto.EmailCodeRequestDto
import bd.kmp.user.data.datasource.remote.dto.NameRequestDto
import bd.kmp.user.data.datasource.remote.dto.PasswordRequestDto
import bd.kmp.user.data.datasource.remote.dto.ProfileDto
import io.ktor.client.HttpClient
import io.ktor.client.call.body
import io.ktor.client.request.forms.formData
import io.ktor.client.request.forms.submitFormWithBinaryData
import io.ktor.client.request.get
import io.ktor.client.request.post
import io.ktor.client.request.setBody
import io.ktor.client.statement.HttpResponse
import io.ktor.http.ContentType
import io.ktor.http.Headers
import io.ktor.http.HttpHeaders
import io.ktor.http.contentType

/** Relative paths, so a path-based UAT base URL keeps its `/uat/` prefix. */
internal object UserUrls {
    const val ME = "api/v1/me"
    const val PROFILE = "api/v1/me/profile"
    const val PHOTO = "api/v1/me/photo"
    const val REMOVE_PHOTO = "api/v1/me/remove-photo"
    const val PASSWORD = "api/v1/me/password"
    const val EMAIL_CODE = "api/v1/me/email-code"
    const val EMAIL = "api/v1/me/email"
    const val DELETE_CODE = "api/v1/me/delete-code"
    const val DELETE = "api/v1/me/delete"
}

class UserApiImpl(private val client: HttpClient) : UserApi {

    override suspend fun profile(): ProfileDto = client.get(UserUrls.ME).profile()

    override suspend fun updateName(body: NameRequestDto): ProfileDto = postJson(UserUrls.PROFILE, body).profile()

    override suspend fun uploadPhoto(fileName: String, bytes: ByteArray): ProfileDto =
        client.submitFormWithBinaryData(
            url = UserUrls.PHOTO,
            formData = formData {
                append(
                    key = PHOTO_PART,
                    value = bytes,
                    headers = Headers.build {
                        // The server reads the real type from the bytes.
                        append(HttpHeaders.ContentType, ContentType.Application.OctetStream.toString())
                        append(HttpHeaders.ContentDisposition, "filename=\"${fileName.safeFileName()}\"")
                    },
                )
            },
        ).profile()

    override suspend fun removePhoto(): ProfileDto = client.post(UserUrls.REMOVE_PHOTO).profile()

    override suspend fun changePassword(body: PasswordRequestDto) {
        postJson(UserUrls.PASSWORD, body)
    }

    override suspend fun sendEmailChangeCode(body: EmailCodeRequestDto) {
        postJson(UserUrls.EMAIL_CODE, body)
    }

    override suspend fun changeEmail(body: ChangeEmailRequestDto): ProfileDto =
        postJson(UserUrls.EMAIL, body).profile()

    override suspend fun sendDeleteCode() {
        client.post(UserUrls.DELETE_CODE)
    }

    override suspend fun deleteAccount(body: DeleteRequestDto) {
        postJson(UserUrls.DELETE, body)
    }

    private suspend fun HttpResponse.profile(): ProfileDto = body<ApiEnvelope<ProfileDto>>().requireData()

    private suspend inline fun <reified T : Any> postJson(path: String, body: T): HttpResponse =
        client.post(path) {
            contentType(ContentType.Application.Json)
            setBody(body)
        }

    /** Keeps the header well formed whatever the picker named the file. */
    private fun String.safeFileName() = filter { it.isLetterOrDigit() || it in "._-" }.ifEmpty { DEFAULT_FILE_NAME }

    private companion object {
        const val PHOTO_PART = "photo"
        const val DEFAULT_FILE_NAME = "photo.jpg"
    }
}
