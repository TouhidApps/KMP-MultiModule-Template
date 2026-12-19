package bd.kmp.common.localization

object StringsEn : Strings {
    override val appName: String
        get() = "KMP.BD"
    override val appSlogan: String
        get() = "Kotlin Multiplatform"
    override val home: String
        get() = "Home"
    override val titleAboutUs: String
        get() = "About Us"
    override val alert: String
        get() = "Alert"
    override val thisWillOpenBrowserLink: String
        get() = "This will open browser link, Want to continue?"
    override val okContinue: String
        get() = "Continue"
    override val loadFlowers: String
        get() = "Load Flowers"
    override val totalItemShowing: String
        get() = "Total item showing:"
    override val privacyPolicy: String
        get() = "Privacy Policy"
    override val thirdPartyLicense: String
        get() = "Third Party Licenses"
    override val prominentDisclosure: String
        get() = "Prominent Disclosure"
    override val engineeringTools: String
        get() = "Engineering Tools"
    override val contactUs: String
        get() = "Contact Us"
    override val language: String
        get() = "Language"
    override val more: String
        get() = "More"
    override val notifications: String
        get() = "Notifications"
    override val notificationsEmpty: String
        get() = "No notifications yet"
    override val notices: String
        get() = "Notices"
    override val notice: String
        get() = "Notice"
    override val noticesEmpty: String
        get() = "No notices right now"
    override val noticeEnded: String
        get() = "This notice has ended."
    override val closeNotice: String
        get() = "Close notice"
    override val noticeInfo: String
        get() = "Info"
    override val noticeWarning: String
        get() = "Warning"
    override val noticeCritical: String
        get() = "Important"
    override val markAllRead: String
        get() = "Mark all read"
    override val settings: String
        get() = "Settings"
    override val darkMode: String
        get() = "Dark mode"
    override val flowerList: String
        get() = "Flower List"
    override val flowerDetails: String
        get() = "Flower Details"
    override val active: String
        get() = "Active"
    override val inactive: String
        get() = "Inactive"
    override val ok: String
        get() = "OK"
    override val cancel: String
        get() = "Cancel"
    override val tryAgain: String
        get() = "Try again"
    override val errorOffline: String
        get() = "No internet connection. Check your connection and try again."
    override val errorTimeout: String
        get() = "The server took too long to answer. Please try again."
    override val errorUnauthorized: String
        get() = "Your session has ended. Please sign in again."
    override val errorNotFound: String
        get() = "We couldn't find what you were looking for."
    override val errorServer: String
        get() = "Something went wrong on our side. Please try again later."
    override val errorMaintenance: String
        get() = "The app is under maintenance. Please try again soon."
    override val errorUnknown: String
        get() = "Something went wrong. Please try again."
    override val welcomeTitle: String
        get() = "Welcome!"
    override val welcomeMessage: String
        get() = "Thanks for installing. Take a look around. You can change the language and theme any time from Settings."
    override val getStarted: String
        get() = "Get started"
    override val updateAvailableTitle: String
        get() = "New version available"
    override val updateRequiredTitle: String
        get() = "Update required"
    override val updateRequiredMessage: String
        get() = "This version is no longer supported. Please update to continue."
    override val updateNow: String
        get() = "Update"
    override val later: String
        get() = "Later"
    override val maintenanceTitle: String
        get() = "We'll be right back"
    override val maintenanceMessage: String
        get() = "The app is under maintenance. Please try again soon."
    override val maintenanceUpcomingTitle: String
        get() = "Scheduled maintenance"
    override fun updateAvailableMessage(version: String) = "Version $version is ready with improvements and fixes."
    override fun maintenanceEndsAt(time: String) = "Expected back by $time"
    override fun maintenanceUpcomingMessage(start: String, end: String?) =
        if (end == null) "The app will be unavailable from $start." else "The app will be unavailable from $start to $end."
    override val account: String
        get() = "Account"
    override val signIn: String
        get() = "Sign in"
    override val signOut: String
        get() = "Sign out"
    override val createAccount: String
        get() = "Create account"
    override val email: String
        get() = "Email"
    override val password: String
        get() = "Password"
    override val nameOptional: String
        get() = "Name (optional)"
    override val showPassword: String
        get() = "Show password"
    override val hidePassword: String
        get() = "Hide password"
    override val forgotPassword: String
        get() = "Forgot password? Sign in with a code"
    override val signInWithCode: String
        get() = "Sign in with a code"
    override val signInWithCodeHint: String
        get() = "We'll email you a 6-digit code. No password needed."
    override val sendCode: String
        get() = "Email me a code"
    override val code: String
        get() = "6-digit code"
    override val resendCode: String
        get() = "Send a new code"
    override val useAnotherEmail: String
        get() = "Use another email"
    override val noAccountYet: String
        get() = "New here? Create an account"
    override val haveAccount: String
        get() = "Already have an account? Sign in"
    override val continueWithGoogle: String
        get() = "Continue with Google"
    override val continueWithApple: String
        get() = "Continue with Apple"
    override val orDivider: String
        get() = "or"
    override val termsOfService: String
        get() = "Terms of Service"
    override val agreeToTerms: String
        get() = "I have read and agree to the Terms of Service and the Privacy Policy."
    override val errorInvalidCredentials: String
        get() = "The email or password is not right."
    override val errorInvalidCode: String
        get() = "That code is wrong or has expired. Ask for a new one."
    override val errorInvalidIdToken: String
        get() = "Signing in with that account did not work. Please try again."
    override val errorProviderDisabled: String
        get() = "This sign-in option is not available."
    override val errorAccountSuspended: String
        get() = "This account is suspended. Please contact us."
    override val errorSignUpClosed: String
        get() = "New sign-ups are closed right now."
    override val errorTooManyTries: String
        get() = "Too many tries. Please wait a few minutes."
    override val errorEmailField: String
        get() = "Check this email address. If it already has an account, sign in."
    override val errorPasswordField: String
        get() = "Use 8 to 128 characters."
    override val errorNameField: String
        get() = "Check your name."
    override val errorCodeField: String
        get() = "Enter the 6-digit code from the email."
    override val errorTermsField: String
        get() = "Please agree to the Terms of Service and the Privacy Policy."
    override val sessionEndedTitle: String
        get() = "Signed out"
    override val sessionEndedMessage: String
        get() = "Your session ended. Please sign in again."
    override fun codeSentTo(email: String) = "We sent a code to $email. It works for 10 minutes."
    override fun signedInAs(email: String) = "Signed in as $email"
    override fun unreadNotifications(count: Int) = if (count == 1) "Notifications, 1 unread" else "Notifications, $count unread"
    override val profile: String
        get() = "Profile"
    override val editProfile: String
        get() = "Edit profile"
    override val name: String
        get() = "Name"
    override val save: String
        get() = "Save"
    override val retry: String
        get() = "Try again"
    override val profilePhoto: String
        get() = "Profile photo"
    override val changePhoto: String
        get() = "Change photo"
    override val removePhoto: String
        get() = "Remove photo"
    override val changePassword: String
        get() = "Change password"
    override val setPassword: String
        get() = "Set a password"
    override val setPasswordHint: String
        get() = "Your account signs in with emailed codes. Add a password to sign in with it too."
    override val currentPassword: String
        get() = "Current password"
    override val newPassword: String
        get() = "New password"
    override val passwordChanged: String
        get() = "Password saved. Your other devices were signed out."
    override val changeEmail: String
        get() = "Change email"
    override val newEmail: String
        get() = "New email"
    override val changeEmailHint: String
        get() = "We'll send a code to the new address to check that it's yours."
    override val emailChanged: String
        get() = "Your email was changed."
    override val deleteAccount: String
        get() = "Delete account"
    override val deleteAccountWarning: String
        get() = "This deletes your account, your photo and your data for good. It can't be undone."
    override val deleteAccountWithCodeHint: String
        get() = "Send a code to your email, then enter it to confirm."
    override val deleteMyAccount: String
        get() = "Delete my account"
    override val accountDeleted: String
        get() = "Your account was deleted."
    override val signInToSeeProfile: String
        get() = "Sign in to see your profile."
    override val errorCurrentPasswordField: String
        get() = "That is not your current password."
    override val errorEmailUnavailable: String
        get() = "Enter a valid email that no other account uses."
    override val errorPhotoField: String
        get() = "Choose a PNG, JPEG or WebP photo up to 5 MB."
    override val help: String
        get() = "Help"
    override val faqs: String
        get() = "Questions and answers"
    override val faqsEmpty: String
        get() = "No questions here yet."
    override val sendFeedback: String
        get() = "Send feedback"
    override val feedbackTopic: String
        get() = "Topic"
    override val feedbackBug: String
        get() = "Something doesn't work"
    override val feedbackFeature: String
        get() = "An idea"
    override val feedbackQuestion: String
        get() = "A question"
    override val feedbackComplaint: String
        get() = "A complaint"
    override val feedbackPraise: String
        get() = "Praise"
    override val feedbackOther: String
        get() = "Something else"
    override val feedbackMessage: String
        get() = "Your message"
    override val errorFeedbackTopic: String
        get() = "Choose a topic."
    override val errorFeedbackMessage: String
        get() = "Write between 5 and 5,000 characters."
    override val feedbackReplyEmail: String
        get() = "Email for a reply (optional)"
    override val feedbackReplyEmailHint: String
        get() = "Leave it empty if you don't need an answer."
    override val errorFeedbackEmail: String
        get() = "Enter a valid email, or leave it empty."
    override val addScreenshot: String
        get() = "Add a screenshot"
    override val removeScreenshot: String
        get() = "Remove screenshot"
    override val errorScreenshotField: String
        get() = "Choose a PNG, JPEG or WebP picture up to 5 MB."
    override val feedbackSend: String
        get() = "Send"
    override val feedbackSent: String
        get() = "Thank you! We got your message."

    override fun screenshotAdded(kilobytes: Int): String = "Screenshot added ($kilobytes KB)"

    override val offlineBanner: String
        get() = "You're offline. Showing what was saved."

    override val warning: String
        get() = "Warning"
    override val deleteAccountConfirmTitle: String
        get() = "Delete your account?"
    override val removePhotoConfirmTitle: String
        get() = "Remove your photo?"
    override val removePhotoConfirmMessage: String
        get() = "Your profile will show a plain icon instead."
}
