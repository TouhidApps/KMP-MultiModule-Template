package bd.kmp.user.presentation.profile

import bd.kmp.ui.dialog.ConfirmDialog
import androidx.compose.runtime.setValue
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.mutableStateOf
import bd.kmp.ui.picker.rememberImagePicker
import bd.kmp.user.domain.model.PickedPhoto
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.KeyboardArrowRight
import androidx.compose.material.icons.filled.Edit
import androidx.compose.material.icons.filled.Person
import androidx.compose.material3.Button
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.ListItem
import androidx.compose.material3.ListItemDefaults
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.unit.dp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import bd.kmp.common.localization.Strings
import bd.kmp.ui.customUI.ErrorMessageWithIcon
import bd.kmp.ui.customUI.FormColumn
import bd.kmp.ui.customUI.FormErrorText
import bd.kmp.ui.customUI.FormTextField
import bd.kmp.ui.customUI.MyAsyncImage
import bd.kmp.ui.customUI.ProgressUi
import bd.kmp.ui.nav.Route
import bd.kmp.ui.rememberScreenEnv
import bd.kmp.user.domain.model.Profile
import bd.kmp.user.domain.model.UserField
import bd.kmp.user.presentation.components.general
import bd.kmp.user.presentation.components.under
import bd.kmp.user.presentation.components.userMessage

private val PHOTO_SIZE = 112.dp


/** The longest side of an uploaded photo: plenty for a profile picture, small to send. */
private const val PHOTO_MAX_SIDE = 1024

@Composable
fun ProfileScreen(contract: ProfileContract) {
    val env = rememberScreenEnv()
    val state by contract.state.collectAsStateWithLifecycle()
    // Each time the screen shows, so a changed email or password shows here too.
    LaunchedEffect(contract) { contract.onEvent(ProfileEvents.Load) }
    val pickPhoto = rememberImagePicker(PHOTO_MAX_SIDE) { image ->
        contract.onEvent(ProfileEvents.PhotoPicked(PickedPhoto(image.fileName, image.bytes)))
    }

    val profile = state.profile
    when {
        state.isLoading -> ProgressUi(true)
        state.notSignedIn -> SignedOutContent(env.strings) { env.navigate(Route.SignIn) }
        profile == null -> FormColumn {
            ErrorMessageWithIcon(state.loadError?.let(env.strings::userMessage))
            Button(onClick = { contract.onEvent(ProfileEvents.Load) }) { Text(env.strings.retry) }
        }
        else -> ProfileContent(
            state = state,
            profile = profile,
            strings = env.strings,
            onEvent = contract::onEvent,
            onPickPhoto = pickPhoto,
            onOpen = env.navigate,
        )
    }
    ProgressUi(state.isSaving)
}

@Composable
private fun SignedOutContent(strings: Strings, onSignIn: () -> Unit) {
    FormColumn {
        Text(strings.signInToSeeProfile, style = MaterialTheme.typography.bodyLarge)
        Button(onClick = onSignIn, modifier = Modifier.fillMaxWidth()) { Text(strings.signIn) }
    }
}

/** [onPickPhoto] is null where the platform has no photo picker. */
@Composable
fun ProfileContent(
    state: ProfileState,
    profile: Profile,
    strings: Strings,
    onEvent: (ProfileEvents) -> Unit,
    onPickPhoto: (() -> Unit)?,
    onOpen: (Route) -> Unit,
) {
    FormColumn {
        PhotoSection(profile.photoUrl, strings, onPickPhoto, onRemove = { onEvent(ProfileEvents.RemovePhoto) })
        FormErrorText(strings.under(state.error, UserField.Photo))
        if (state.isEditingName) {
            NameEditor(state, strings, onEvent)
        } else {
            ListItem(
                overlineContent = { Text(strings.name) },
                headlineContent = { Text(profile.name ?: "—") },
                trailingContent = {
                    IconButton(onClick = { onEvent(ProfileEvents.EditName) }) {
                        Icon(Icons.Filled.Edit, contentDescription = strings.editProfile)
                    }
                },
            )
        }
        ListItem(overlineContent = { Text(strings.email) }, headlineContent = { Text(profile.email) })
        FormErrorText(strings.general(state.error, UserField.Name, UserField.Photo))
        HorizontalDivider()
        AccountRow(if (profile.hasPassword) strings.changePassword else strings.setPassword) {
            onOpen(Route.ChangePassword(hasPassword = profile.hasPassword))
        }
        AccountRow(strings.changeEmail) { onOpen(Route.ChangeEmail) }
        AccountRow(strings.deleteAccount, color = MaterialTheme.colorScheme.error) {
            onOpen(Route.DeleteAccount(hasPassword = profile.hasPassword))
        }
    }
}

@Composable
private fun PhotoSection(photoUrl: String?, strings: Strings, onPick: (() -> Unit)?, onRemove: () -> Unit) {
    var confirmingRemove by rememberSaveable { mutableStateOf(false) }
    if (confirmingRemove) {
        ConfirmDialog(
            title = strings.removePhotoConfirmTitle,
            message = strings.removePhotoConfirmMessage,
            confirmText = strings.removePhoto,
            onConfirm = {
                confirmingRemove = false
                onRemove()
            },
            onDismiss = { confirmingRemove = false },
        )
    }
    Column(Modifier.fillMaxWidth(), horizontalAlignment = Alignment.CenterHorizontally) {
        val photoModifier = Modifier.size(PHOTO_SIZE).clip(CircleShape)
        if (photoUrl != null) {
            MyAsyncImage(photoUrl, strings.profilePhoto, photoModifier, ContentScale.Crop)
        } else {
            Box(photoModifier.background(MaterialTheme.colorScheme.secondaryContainer), Alignment.Center) {
                Icon(
                    Icons.Filled.Person,
                    contentDescription = strings.profilePhoto,
                    tint = MaterialTheme.colorScheme.onSecondaryContainer,
                    modifier = Modifier.size(PHOTO_SIZE / 2),
                )
            }
        }
        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            if (onPick != null) TextButton(onClick = onPick) { Text(strings.changePhoto) }
            if (photoUrl != null) TextButton(onClick = { confirmingRemove = true }) { Text(strings.removePhoto) }
        }
    }
}

@Composable
private fun NameEditor(state: ProfileState, strings: Strings, onEvent: (ProfileEvents) -> Unit) {
    FormTextField(
        value = state.nameDraft,
        onValueChange = { onEvent(ProfileEvents.NameChanged(it)) },
        label = strings.name,
        keyboardType = KeyboardType.Text,
        error = strings.under(state.error, UserField.Name),
        onDone = { onEvent(ProfileEvents.SaveName) },
    )
    Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
        Button(onClick = { onEvent(ProfileEvents.SaveName) }) { Text(strings.save) }
        OutlinedButton(onClick = { onEvent(ProfileEvents.CancelEditName) }) { Text(strings.cancel) }
    }
}

@Composable
private fun AccountRow(text: String, color: Color? = null, onClick: () -> Unit) {
    ListItem(
        headlineContent = { Text(text) },
        trailingContent = { Icon(Icons.AutoMirrored.Filled.KeyboardArrowRight, contentDescription = null) },
        colors = ListItemDefaults.colors(headlineColor = color ?: MaterialTheme.colorScheme.onSurface),
        modifier = Modifier.clickable(onClick = onClick),
    )
}
