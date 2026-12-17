package bd.kmp.user.data.repository

import bd.kmp.common.error.UiError
import bd.kmp.network.HttpStatusException
import bd.kmp.network.ResultNet
import bd.kmp.network.TokenStore
import bd.kmp.network.asNetworkError
import bd.kmp.network.toUiError
import bd.kmp.user.data.datasource.remote.api.UserApi
import bd.kmp.user.data.datasource.remote.dto.ChangeEmailRequestDto
import bd.kmp.user.data.datasource.remote.dto.DeleteRequestDto
import bd.kmp.user.data.datasource.remote.dto.EmailCodeRequestDto
import bd.kmp.user.data.datasource.remote.dto.NameRequestDto
import bd.kmp.user.data.datasource.remote.dto.PasswordRequestDto
import bd.kmp.user.data.datasource.remote.dto.ProfileDto
import bd.kmp.user.data.mapper.toDomain
import bd.kmp.user.data.mapper.toUserError
import bd.kmp.user.domain.model.PickedPhoto
import bd.kmp.user.domain.model.Profile
import bd.kmp.user.domain.model.UserError
import bd.kmp.user.domain.repository.UserRepository
import kotlinx.coroutines.CancellationException

/**
 * @param onTokensChanged drops the tokens the HTTP client keeps in memory
 *   (`HttpClient.forgetCachedTokens()`) after the account is deleted.
 */
class UserRepositoryImpl(
    private val api: UserApi,
    private val store: TokenStore,
    private val onTokensChanged: () -> Unit,
) : UserRepository {

    override suspend fun profile(): ResultNet<Profile, UserError> {
        // Signed out: no call, so no "session ended" notice either.
        if (store.load() == null) return ResultNet.Error(UserError.NotSignedIn)
        return profileCall { api.profile() }
    }

    override suspend fun updateName(name: String?) = profileCall { api.updateName(NameRequestDto(name)) }

    override suspend fun uploadPhoto(photo: PickedPhoto) = profileCall { api.uploadPhoto(photo.fileName, photo.bytes) }

    override suspend fun removePhoto() = profileCall { api.removePhoto() }

    override suspend fun changePassword(current: String?, new: String) =
        userCall { api.changePassword(PasswordRequestDto(current, new)) }

    override suspend fun sendEmailChangeCode(email: String) =
        userCall { api.sendEmailChangeCode(EmailCodeRequestDto(email)) }

    override suspend fun changeEmail(email: String, code: String) =
        profileCall { api.changeEmail(ChangeEmailRequestDto(email, code)) }

    override suspend fun sendDeleteCode() = userCall { api.sendDeleteCode() }

    override suspend fun deleteAccount(password: String?, code: String?) = userCall {
        api.deleteAccount(DeleteRequestDto(password, code))
        // The server revoked every token with the account.
        store.clear()
        onTokensChanged()
    }

    private suspend fun profileCall(call: suspend () -> ProfileDto): ResultNet<Profile, UserError> =
        userCall { call().toDomain() }

    private suspend fun <T> userCall(block: suspend () -> T): ResultNet<T, UserError> =
        try {
            ResultNet.Success(block())
        } catch (e: CancellationException) {
            throw e
        } catch (e: HttpStatusException) {
            ResultNet.Error(e.toUserError())
        } catch (e: Exception) {
            val error = e.asNetworkError().toUiError()
            ResultNet.Error(if (error == UiError.Unauthorized) UserError.NotSignedIn else UserError.Network(error))
        }
}
