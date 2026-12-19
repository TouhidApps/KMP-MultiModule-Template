package bd.kmp.common.localization

interface Strings {
    val appName: String
    val appSlogan: String
    val home: String
    val titleAboutUs: String
    val alert: String
    val thisWillOpenBrowserLink: String
    val okContinue: String
    val loadFlowers: String
    val totalItemShowing: String
    val privacyPolicy: String
    val thirdPartyLicense: String
    val prominentDisclosure: String
    val engineeringTools: String
    val contactUs: String
    val language: String
    val more: String
    val notifications: String
    val notificationsEmpty: String
    val notices: String
    val notice: String
    val noticesEmpty: String
    val noticeEnded: String
    val closeNotice: String
    val noticeInfo: String
    val noticeWarning: String
    val noticeCritical: String
    val markAllRead: String
    val settings: String
    val darkMode: String

    // Common
    val flowerList: String
    val flowerDetails: String
    val active: String
    val inactive: String
    val ok: String
    val cancel: String
    val tryAgain: String
    val errorOffline: String
    val errorTimeout: String
    val errorUnauthorized: String
    val errorNotFound: String
    val errorServer: String
    val errorMaintenance: String
    val errorUnknown: String
    val welcomeTitle: String
    val welcomeMessage: String
    val getStarted: String
    val updateAvailableTitle: String
    val updateRequiredTitle: String
    val updateRequiredMessage: String
    val updateNow: String
    val later: String
    val maintenanceTitle: String
    val maintenanceMessage: String
    val maintenanceUpcomingTitle: String
    fun updateAvailableMessage(version: String): String
    fun maintenanceEndsAt(time: String): String
    /** [end] is null when the window has no known end. */
    fun maintenanceUpcomingMessage(start: String, end: String?): String

    // Sign-in (feature/auth)
    val account: String
    val signIn: String
    val signOut: String
    val createAccount: String
    val email: String
    val password: String
    val nameOptional: String
    val showPassword: String
    val hidePassword: String
    val forgotPassword: String
    val signInWithCode: String
    val signInWithCodeHint: String
    val sendCode: String
    val code: String
    val resendCode: String
    val useAnotherEmail: String
    val noAccountYet: String
    val haveAccount: String
    val continueWithGoogle: String
    val continueWithApple: String
    val orDivider: String
    val termsOfService: String
    val agreeToTerms: String
    val errorInvalidCredentials: String
    val errorInvalidCode: String
    val errorInvalidIdToken: String
    val errorProviderDisabled: String
    val errorAccountSuspended: String
    val errorSignUpClosed: String
    val errorTooManyTries: String
    val errorEmailField: String
    val errorPasswordField: String
    val errorNameField: String
    val errorCodeField: String
    val errorTermsField: String
    val sessionEndedTitle: String
    val sessionEndedMessage: String
    fun codeSentTo(email: String): String
    fun signedInAs(email: String): String
    fun unreadNotifications(count: Int): String

    // Profile (feature/user)
    val profile: String
    val editProfile: String
    val name: String
    val save: String
    val retry: String
    val profilePhoto: String
    val changePhoto: String
    val removePhoto: String
    val changePassword: String
    val setPassword: String
    val setPasswordHint: String
    val currentPassword: String
    val newPassword: String
    val passwordChanged: String
    val changeEmail: String
    val newEmail: String
    val changeEmailHint: String
    val emailChanged: String
    val deleteAccount: String
    val deleteAccountWarning: String
    val deleteAccountWithCodeHint: String
    val deleteMyAccount: String
    val accountDeleted: String
    val signInToSeeProfile: String
    val errorCurrentPasswordField: String
    val errorEmailUnavailable: String
    val errorPhotoField: String
    val help: String
    val faqs: String
    val faqsEmpty: String
    val sendFeedback: String
    val feedbackTopic: String
    val feedbackBug: String
    val feedbackFeature: String
    val feedbackQuestion: String
    val feedbackComplaint: String
    val feedbackPraise: String
    val feedbackOther: String
    val feedbackMessage: String
    val errorFeedbackTopic: String
    val errorFeedbackMessage: String
    val feedbackReplyEmail: String
    val feedbackReplyEmailHint: String
    val errorFeedbackEmail: String
    val addScreenshot: String
    val removeScreenshot: String
    val errorScreenshotField: String
    val feedbackSend: String
    val feedbackSent: String

    /** "Screenshot added (230 KB)". */
    fun screenshotAdded(kilobytes: Int): String

    /** Shown at the top while there is no connection. */
    val offlineBanner: String

    /** The danger dialog's icon, for screen readers. */
    val warning: String
    val deleteAccountConfirmTitle: String
    val removePhotoConfirmTitle: String
    val removePhotoConfirmMessage: String
}
