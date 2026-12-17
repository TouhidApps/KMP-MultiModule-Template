package bd.kmp.user

import bd.kmp.common.error.UiError
import bd.kmp.network.AuthTokens
import bd.kmp.network.NetworkConfig
import bd.kmp.network.ResultNet
import bd.kmp.network.TokenStore
import bd.kmp.network.createHttpClient
import bd.kmp.user.data.datasource.remote.api.UserApiImpl
import bd.kmp.user.data.repository.UserRepositoryImpl
import bd.kmp.user.domain.model.PickedPhoto
import bd.kmp.user.domain.model.Profile
import bd.kmp.user.domain.model.UserError
import bd.kmp.user.domain.model.UserField
import io.ktor.client.engine.mock.MockEngine
import io.ktor.client.engine.mock.MockRequestHandleScope
import io.ktor.client.engine.mock.respond
import io.ktor.client.request.HttpRequestData
import io.ktor.client.request.HttpResponseData
import io.ktor.http.HttpHeaders
import io.ktor.http.HttpMethod
import io.ktor.http.HttpStatusCode
import io.ktor.http.content.TextContent
import io.ktor.http.headersOf
import kotlinx.coroutines.test.runTest
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNull
import kotlin.test.assertTrue

class UserRepositoryImplTest {

    private val config = NetworkConfig(baseUrl = "https://test.local/uat/", isDebug = false, retryDelayMillis = 1)
    private val json = headersOf(HttpHeaders.ContentType, "application/json")
    private val store = MemoryStore().apply { tokens = AuthTokens("a1", "r1") }
    private val requests = mutableListOf<HttpRequestData>()
    private var tokensChanged = 0

    private val profileJson = """{"data":{"id":"u1","email":"sam@example.com","name":"Sam",""" +
        """"createdAt":"2026-01-01T00:00:00Z","hasPassword":false,""" +
        """"photoUrl":"https://test.local/uat/files/public/a.png"},"error":null}"""
    private val profile = Profile(
        id = "u1",
        email = "sam@example.com",
        name = "Sam",
        hasPassword = false,
        photoUrl = "https://test.local/uat/files/public/a.png",
    )

    private fun repository(handler: suspend MockRequestHandleScope.(HttpRequestData) -> HttpResponseData) =
        UserRepositoryImpl(
            api = UserApiImpl(createHttpClient(config, engine = MockEngine { requests += it; handler(it) })),
            store = store,
            onTokensChanged = { tokensChanged++ },
        )

    private fun MockRequestHandleScope.error(status: HttpStatusCode, code: String, fields: String = "") =
        respond("""{"data":null,"error":{"code":"$code","message":"x"$fields}}""", status, json)

    private val HttpRequestData.text get() = (body as TextContent).text
    private val last get() = requests.last()

    @Test
    fun theProfileComesFromMe() = runTest {
        val result = repository { respond(profileJson, headers = json) }.profile()

        assertEquals(ResultNet.Success(profile), result)
        assertEquals("/uat/api/v1/me", last.url.encodedPath)
    }

    @Test
    fun withoutTokensTheProfileIsNotAsked() = runTest {
        store.tokens = null

        val result = repository { respond(profileJson, headers = json) }.profile()

        assertEquals(ResultNet.Error(UserError.NotSignedIn), result)
        assertTrue(requests.isEmpty())
    }

    @Test
    fun theNameIsPostedAndAClearedNameSendsNoName() = runTest {
        val repository = repository { respond(profileJson, headers = json) }

        repository.updateName("Sam")
        val named = last.text
        repository.updateName(null)

        assertEquals("/uat/api/v1/me/profile", last.url.encodedPath)
        assertEquals("""{"name":"Sam"}""", named)
        assertEquals("{}", last.text)
    }

    @Test
    fun aPhotoIsSentAsTheMultipartPhotoPart() = runTest {
        val repository = repository { respond(profileJson, headers = json) }

        val uploaded = repository.uploadPhoto(PickedPhoto("me \"1\".jpg", byteArrayOf(1, 2, 3)))
        val upload = last
        repository.removePhoto()

        assertEquals(ResultNet.Success(profile), uploaded)
        assertEquals("/uat/api/v1/me/photo", upload.url.encodedPath)
        assertEquals(HttpMethod.Post, upload.method)
        val body = upload.body
        assertTrue(body.contentType.toString().startsWith("multipart/form-data"), "${body.contentType}")
        assertEquals("/uat/api/v1/me/remove-photo", last.url.encodedPath)
    }

    @Test
    fun passwordAndEmailChangesPostTheirFields() = runTest {
        val repository = repository { request ->
            if (request.url.encodedPath.endsWith("/email")) respond(profileJson, headers = json)
            else respond("""{"data":{"changed":true},"error":null}""", headers = json)
        }

        repository.changePassword(current = null, new = "first password")
        val firstPassword = last.text
        repository.changePassword(current = "old one", new = "new password")
        val changed = last.text
        repository.sendEmailChangeCode("new@example.com")
        val codeRequest = last
        repository.changeEmail("new@example.com", "123456")

        assertEquals("""{"newPassword":"first password"}""", firstPassword)
        assertEquals("""{"currentPassword":"old one","newPassword":"new password"}""", changed)
        assertEquals("/uat/api/v1/me/email-code", codeRequest.url.encodedPath)
        assertEquals("""{"email":"new@example.com"}""", codeRequest.text)
        assertEquals("/uat/api/v1/me/email", last.url.encodedPath)
        assertEquals("""{"email":"new@example.com","code":"123456"}""", last.text)
    }

    @Test
    fun deletingTheAccountForgetsTheTokens() = runTest {
        val repository = repository { respond("""{"data":{"deleted":true},"error":null}""", headers = json) }

        repository.sendDeleteCode()
        val codeRequest = last.url.encodedPath
        val result = repository.deleteAccount(password = null, code = "123456")

        assertEquals("/uat/api/v1/me/delete-code", codeRequest)
        assertEquals("/uat/api/v1/me/delete", last.url.encodedPath)
        assertEquals("""{"code":"123456"}""", last.text)
        assertEquals(ResultNet.Success(Unit), result)
        assertNull(store.tokens)
        assertEquals(1, tokensChanged)
    }

    @Test
    fun aFailedDeletionKeepsTheTokens() = runTest {
        val repository = repository {
            error(HttpStatusCode.UnprocessableEntity, "validation_error", ""","fields":{"password":["x"]}""")
        }

        val result = repository.deleteAccount(password = "nope", code = null)

        assertEquals(ResultNet.Error(UserError.InvalidField(UserField.Password)), result)
        assertEquals(AuthTokens("a1", "r1"), store.tokens)
    }

    @Test
    fun serverErrorsBecomeUserErrors() = runTest {
        val cases = listOf(
            Triple(HttpStatusCode.UnprocessableEntity, "currentPassword", UserError.InvalidField(UserField.CurrentPassword)),
            Triple(HttpStatusCode.UnprocessableEntity, "newPassword", UserError.InvalidField(UserField.NewPassword)),
            Triple(HttpStatusCode.UnprocessableEntity, "email", UserError.InvalidField(UserField.Email)),
            Triple(HttpStatusCode.UnprocessableEntity, "code", UserError.InvalidField(UserField.Code)),
            Triple(HttpStatusCode.UnprocessableEntity, "photo", UserError.InvalidField(UserField.Photo)),
            Triple(HttpStatusCode.UnprocessableEntity, "name", UserError.InvalidField(UserField.Name)),
        )
        cases.forEach { (status, field, expected) ->
            val result = repository {
                error(status, "validation_error", ""","fields":{"$field":["x"]}""")
            }.changePassword("a", "b")
            assertEquals(ResultNet.Error(expected), result, field)
        }

        val limited = repository { error(HttpStatusCode.TooManyRequests, "too_many_requests") }.sendDeleteCode()
        val tooLarge = repository { error(HttpStatusCode.PayloadTooLarge, "content_too_large") }
            .uploadPhoto(PickedPhoto("a.jpg", byteArrayOf(1)))
        val signedOut = repository { error(HttpStatusCode.Unauthorized, "invalid_access_token") }.profile()
        val broken = repository { error(HttpStatusCode.InternalServerError, "internal") }.profile()

        assertEquals(ResultNet.Error(UserError.TooManyRequests), limited)
        assertEquals(ResultNet.Error(UserError.InvalidField(UserField.Photo)), tooLarge)
        assertEquals(ResultNet.Error(UserError.NotSignedIn), signedOut)
        assertEquals(ResultNet.Error(UserError.Network(UiError.Server)), broken)
    }

    private class MemoryStore : TokenStore {
        var tokens: AuthTokens? = null
        override suspend fun load() = tokens
        override suspend fun save(tokens: AuthTokens) {
            this.tokens = tokens
        }
        override suspend fun clear() {
            tokens = null
        }
    }
}
