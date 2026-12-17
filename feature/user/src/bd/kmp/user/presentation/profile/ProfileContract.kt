package bd.kmp.user.presentation.profile

import bd.kmp.user.domain.model.PickedPhoto
import bd.kmp.user.domain.model.Profile
import bd.kmp.user.domain.model.UserError
import kotlinx.coroutines.flow.StateFlow

data class ProfileState(
    val isLoading: Boolean = true,
    val profile: Profile? = null,
    /** No session: the screen offers Sign in instead of the profile. */
    val notSignedIn: Boolean = false,
    /** Loading failed: the screen offers Try again. */
    val loadError: UserError? = null,
    val isEditingName: Boolean = false,
    val nameDraft: String = "",
    /** A name or photo change is on its way. */
    val isSaving: Boolean = false,
    /** Why the last name or photo change failed. */
    val error: UserError? = null,
)

sealed interface ProfileEvents {
    /** Sent each time the screen shows, so changes made on other screens appear. */
    data object Load : ProfileEvents
    data object EditName : ProfileEvents
    data class NameChanged(val name: String) : ProfileEvents
    data object SaveName : ProfileEvents
    data object CancelEditName : ProfileEvents
    data class PhotoPicked(val photo: PickedPhoto) : ProfileEvents
    data object RemovePhoto : ProfileEvents
}

interface ProfileContract {
    val state: StateFlow<ProfileState>
    fun onEvent(event: ProfileEvents)
}
