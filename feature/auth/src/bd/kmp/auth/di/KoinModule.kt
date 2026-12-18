package bd.kmp.auth.di

import bd.kmp.auth.data.AuthClientInfo
import bd.kmp.auth.data.datasource.remote.api.AuthApi
import bd.kmp.auth.data.datasource.remote.api.AuthApiImpl
import bd.kmp.auth.data.repository.AuthRepositoryImpl
import bd.kmp.auth.domain.NoSocialSignIn
import bd.kmp.auth.domain.SocialSignIn
import bd.kmp.auth.domain.repository.AuthRepository
import bd.kmp.auth.domain.usecase.GetCurrentUserUseCase
import bd.kmp.auth.domain.usecase.RegisterUseCase
import bd.kmp.auth.domain.usecase.SendCodeUseCase
import bd.kmp.auth.domain.usecase.SignInUseCase
import bd.kmp.auth.domain.usecase.SignOutUseCase
import bd.kmp.auth.domain.usecase.SocialSignInUseCase
import bd.kmp.auth.domain.usecase.VerifyCodeUseCase
import bd.kmp.auth.presentation.code.EmailCodeViewModel
import bd.kmp.auth.presentation.signin.SignInViewModel
import bd.kmp.auth.presentation.signup.SignUpViewModel
import bd.kmp.common.env.AppEnvironment
import bd.kmp.common.platform.currentAppPlatform
import bd.kmp.network.AccountSignal
import bd.kmp.network.forgetCachedTokens
import bd.kmp.ui.LocalizationManager
import io.ktor.client.HttpClient
import org.koin.core.module.Module
import org.koin.core.module.dsl.viewModel
import org.koin.dsl.module

val authModule: Module = module {
    factory<AuthApi> { AuthApiImpl(get()) }
    single<AuthRepository> {
        val client: HttpClient = get()
        val account: AccountSignal = get()
        AuthRepositoryImpl(
            api = get(),
            store = get(),
            // Drop the client's cached tokens, and let device registration check in again.
            onTokensChanged = {
                client.forgetCachedTokens()
                account.notifyChanged()
            },
            client = AuthClientInfo(
                platform = currentAppPlatform.apiValue,
                appBuild = get<AppEnvironment>().versionCode,
                locale = { LocalizationManager.currentLanguage.name.lowercase() },
            ),
        )
    }
    factory { SignInUseCase(get()) }
    factory { RegisterUseCase(get()) }
    factory { SendCodeUseCase(get()) }
    factory { VerifyCodeUseCase(get()) }
    // Google and Apple buttons stay hidden until an app module binds a real
    // SocialSignIn (docs/features/app-sign-in.md).
    factory { SocialSignInUseCase(get(), getOrNull<SocialSignIn>() ?: NoSocialSignIn) }
    factory { GetCurrentUserUseCase(get()) }
    factory { SignOutUseCase(get()) }

    viewModel { SignInViewModel(get(), get(), get(), get(), get()) }
    viewModel { SignUpViewModel(get()) }
    viewModel { (email: String) -> EmailCodeViewModel(email, get(), get()) }
}
