package bd.kmp.ui.nav

import androidx.navigation3.runtime.NavKey
import androidx.savedstate.serialization.SavedStateConfiguration
import kotlinx.serialization.modules.SerializersModule
import kotlinx.serialization.modules.polymorphic

/** Lets the back stack be saved and restored. Every [Route] must be listed. */
val navSerializersModule = SerializersModule {
    polymorphic(NavKey::class) {
        subclass(Route.Home::class, Route.Home.serializer())
        subclass(Route.Language::class, Route.Language.serializer())
        subclass(Route.FlowerList::class, Route.FlowerList.serializer())
        subclass(Route.FlowerDetails::class, Route.FlowerDetails.serializer())
        subclass(Route.About::class, Route.About.serializer())
        subclass(Route.AboutNext::class, Route.AboutNext.serializer())
        subclass(Route.More::class, Route.More.serializer())
        subclass(Route.Settings::class, Route.Settings.serializer())
        subclass(Route.Notification::class, Route.Notification.serializer())
        subclass(Route.Notices::class, Route.Notices.serializer())
        subclass(Route.NoticeDetails::class, Route.NoticeDetails.serializer())
        subclass(Route.Help::class, Route.Help.serializer())
        subclass(Route.Feedback::class, Route.Feedback.serializer())
        subclass(Route.SignIn::class, Route.SignIn.serializer())
        subclass(Route.SignUp::class, Route.SignUp.serializer())
        subclass(Route.EmailCode::class, Route.EmailCode.serializer())
        subclass(Route.Profile::class, Route.Profile.serializer())
        subclass(Route.ChangePassword::class, Route.ChangePassword.serializer())
        subclass(Route.ChangeEmail::class, Route.ChangeEmail.serializer())
        subclass(Route.DeleteAccount::class, Route.DeleteAccount.serializer())
        subclass(Route.Back::class, Route.Back.serializer())
    }
}

val navSavedStateConfig = SavedStateConfiguration {
    serializersModule = navSerializersModule
}
