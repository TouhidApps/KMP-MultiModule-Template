package bd.kmp.user.presentation.profile

import androidx.lifecycle.viewModelScope
import bd.kmp.common.base.BaseViewModel
import bd.kmp.network.ResultNet
import bd.kmp.user.domain.model.Profile
import bd.kmp.user.domain.model.UserError
import bd.kmp.user.domain.usecase.ChangePhotoUseCase
import bd.kmp.user.domain.usecase.GetProfileUseCase
import bd.kmp.user.domain.usecase.UpdateNameUseCase
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.launch

class ProfileViewModel(
    private val getProfile: GetProfileUseCase,
    private val updateName: UpdateNameUseCase,
    private val changePhoto: ChangePhotoUseCase,
) : BaseViewModel(), ProfileContract {

    private val _state = MutableStateFlow(ProfileState())
    override val state: StateFlow<ProfileState> = _state.asStateFlow()

    override fun onEvent(event: ProfileEvents) {
        when (event) {
            ProfileEvents.Load -> load()
            ProfileEvents.EditName -> _state.update {
                it.copy(isEditingName = true, nameDraft = it.profile?.name.orEmpty(), error = null)
            }
            is ProfileEvents.NameChanged -> _state.update { it.copy(nameDraft = event.name, error = null) }
            ProfileEvents.SaveName -> save(closesNameEditor = true) { updateName(_state.value.nameDraft) }
            ProfileEvents.CancelEditName -> _state.update { it.copy(isEditingName = false, error = null) }
            is ProfileEvents.PhotoPicked -> save { changePhoto(event.photo) }
            ProfileEvents.RemovePhoto -> save { changePhoto(null) }
        }
    }

    private fun load() {
        viewModelScope.launch {
            // A reload keeps the shown profile; only the first load shows a spinner.
            _state.update { it.copy(isLoading = it.profile == null, loadError = null) }
            when (val result = getProfile()) {
                is ResultNet.Success -> _state.update {
                    it.copy(isLoading = false, profile = result.data, notSignedIn = false)
                }
                is ResultNet.Error -> _state.update {
                    val signedOut = result.error == UserError.NotSignedIn
                    it.copy(
                        isLoading = false,
                        notSignedIn = signedOut,
                        profile = it.profile.takeUnless { signedOut },
                        loadError = result.error.takeUnless { signedOut },
                    )
                }
            }
        }
    }

    /** Runs one change at a time; the answer is the updated profile. */
    private fun save(closesNameEditor: Boolean = false, change: suspend () -> ResultNet<Profile, UserError>) {
        if (_state.value.isSaving) return
        viewModelScope.launch {
            _state.update { it.copy(isSaving = true, error = null) }
            when (val result = change()) {
                is ResultNet.Success -> _state.update {
                    it.copy(
                        isSaving = false,
                        profile = result.data,
                        isEditingName = it.isEditingName && !closesNameEditor,
                    )
                }
                is ResultNet.Error -> _state.update {
                    it.copy(isSaving = false, error = result.error, notSignedIn = result.error == UserError.NotSignedIn)
                }
            }
        }
    }
}
