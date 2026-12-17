package bd.kmp.user.domain.usecase

import bd.kmp.network.ResultNet
import bd.kmp.user.domain.UserValidator
import bd.kmp.user.domain.model.PickedPhoto
import bd.kmp.user.domain.model.Profile
import bd.kmp.user.domain.model.UserError
import bd.kmp.user.domain.model.UserField
import bd.kmp.user.domain.repository.UserRepository

/** Uploads [photo], or removes the photo when it is null. */
class ChangePhotoUseCase(private val repository: UserRepository) {
    suspend operator fun invoke(photo: PickedPhoto?): ResultNet<Profile, UserError> = when {
        photo == null -> repository.removePhoto()
        photo.bytes.size > UserValidator.PHOTO_MAX_BYTES -> ResultNet.Error(UserError.InvalidField(UserField.Photo))
        else -> repository.uploadPhoto(photo)
    }
}
