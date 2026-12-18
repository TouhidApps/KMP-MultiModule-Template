package bd.kmp.user.di

import bd.kmp.network.AccountSignal
import bd.kmp.network.forgetCachedTokens
import bd.kmp.user.data.datasource.remote.api.UserApi
import bd.kmp.user.data.datasource.remote.api.UserApiImpl
import bd.kmp.user.data.repository.UserRepositoryImpl
import bd.kmp.user.domain.repository.UserRepository
import bd.kmp.user.domain.usecase.ChangeEmailUseCase
import bd.kmp.user.domain.usecase.ChangePasswordUseCase
import bd.kmp.user.domain.usecase.ChangePhotoUseCase
import bd.kmp.user.domain.usecase.DeleteAccountUseCase
import bd.kmp.user.domain.usecase.GetProfileUseCase
import bd.kmp.user.domain.usecase.SendDeleteCodeUseCase
import bd.kmp.user.domain.usecase.SendEmailChangeCodeUseCase
import bd.kmp.user.domain.usecase.UpdateNameUseCase
import bd.kmp.user.presentation.deleteaccount.DeleteAccountViewModel
import bd.kmp.user.presentation.email.ChangeEmailViewModel
import bd.kmp.user.presentation.password.ChangePasswordViewModel
import bd.kmp.user.presentation.profile.ProfileViewModel
import io.ktor.client.HttpClient
import org.koin.core.module.Module
import org.koin.core.module.dsl.viewModel
import org.koin.dsl.module

val userModule: Module = module {
    factory<UserApi> { UserApiImpl(get()) }
    single<UserRepository> {
        val client: HttpClient = get()
        val account: AccountSignal = get()
        UserRepositoryImpl(
            api = get(),
            store = get(),
            onTokensChanged = {
                client.forgetCachedTokens()
                account.notifyChanged()
            },
        )
    }
    factory { GetProfileUseCase(get()) }
    factory { UpdateNameUseCase(get()) }
    factory { ChangePhotoUseCase(get()) }
    factory { ChangePasswordUseCase(get()) }
    factory { SendEmailChangeCodeUseCase(get()) }
    factory { ChangeEmailUseCase(get()) }
    factory { SendDeleteCodeUseCase(get()) }
    factory { DeleteAccountUseCase(get()) }

    viewModel { ProfileViewModel(get(), get(), get()) }
    viewModel { (hasPassword: Boolean) -> ChangePasswordViewModel(hasPassword, get()) }
    viewModel { ChangeEmailViewModel(get(), get()) }
    viewModel { (hasPassword: Boolean) -> DeleteAccountViewModel(hasPassword, get(), get()) }
}
