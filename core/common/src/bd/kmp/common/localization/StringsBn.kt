package bd.kmp.common.localization

object StringsBn : Strings {
    override val appName: String
        get() = "KMP.BD"
    override val appSlogan: String
        get() = "কটলিন মাল্টি-প্লাটফর্ম"
    override val home: String
        get() = "হোম"
    override val titleAboutUs: String
        get() = "এ্যাবাউট"
    override val alert: String
        get() = "এ্যালার্ট"
    override val thisWillOpenBrowserLink: String
        get() = "এটি ব্রাউজারে লিংক ওপেন করবে। চালিয়ে যেতে চান?"
    override val okContinue: String
        get() = "চালিয়ে যান"
    override val loadFlowers: String
        get() = "ফুলের লিস্ট লোড করুন"
    override val totalItemShowing: String
        get() = "মোট দেখাচ্ছে:"
    override val privacyPolicy: String
        get() = "প্রাইভেসি পলিসি"
    override val thirdPartyLicense: String
        get() = "থার্ড পার্টি লাইসেন্স"
    override val prominentDisclosure: String
        get() = "প্রমিনেন্ট ডিসক্লোজার"
    override val engineeringTools: String
        get() = "ইঞ্জিনিয়ারিং টুলস"
    override val contactUs: String
        get() = "যোগাযোগ"
    override val language: String
        get() = "ভাষা"
    override val more: String
        get() = "আরও"
    override val notifications: String
        get() = "নোটিফিকেশন"
    override val notificationsEmpty: String
        get() = "কোনো নোটিফিকেশন নেই"
    override val notices: String
        get() = "নোটিশ"
    override val notice: String
        get() = "নোটিশ"
    override val noticesEmpty: String
        get() = "এখন কোনো নোটিশ নেই"
    override val noticeEnded: String
        get() = "এই নোটিশের সময় শেষ হয়ে গেছে।"
    override val closeNotice: String
        get() = "নোটিশ বন্ধ করুন"
    override val noticeInfo: String
        get() = "তথ্য"
    override val noticeWarning: String
        get() = "সতর্কতা"
    override val noticeCritical: String
        get() = "জরুরি"
    override val markAllRead: String
        get() = "সব পড়া হয়েছে"
    override val settings: String
        get() = "সেটিংস"
    override val darkMode: String
        get() = "ডার্ক মোড"
    override val flowerList: String
        get() = "ফুলের তালিকা"
    override val flowerDetails: String
        get() = "ফুলের বিস্তারিত"
    override val active: String
        get() = "সক্রিয়"
    override val inactive: String
        get() = "নিষ্ক্রিয়"
    override val ok: String
        get() = "ঠিক আছে"
    override val cancel: String
        get() = "বাতিল"
    override val tryAgain: String
        get() = "আবার চেষ্টা করুন"
    override val errorOffline: String
        get() = "ইন্টারনেট সংযোগ নেই। সংযোগ দেখে আবার চেষ্টা করুন।"
    override val errorTimeout: String
        get() = "সার্ভার সাড়া দিতে বেশি সময় নিচ্ছে। আবার চেষ্টা করুন।"
    override val errorUnauthorized: String
        get() = "আপনার সেশন শেষ হয়েছে। আবার সাইন ইন করুন।"
    override val errorNotFound: String
        get() = "আপনি যা খুঁজছেন তা পাওয়া যায়নি।"
    override val errorServer: String
        get() = "আমাদের দিকে সমস্যা হয়েছে। কিছুক্ষণ পর আবার চেষ্টা করুন।"
    override val errorMaintenance: String
        get() = "অ্যাপটির রক্ষণাবেক্ষণ চলছে। কিছুক্ষণ পর আবার চেষ্টা করুন।"
    override val errorUnknown: String
        get() = "কিছু একটা সমস্যা হয়েছে। আবার চেষ্টা করুন।"
    override val welcomeTitle: String
        get() = "স্বাগতম!"
    override val welcomeMessage: String
        get() = "ইনস্টল করার জন্য ধন্যবাদ। ঘুরে দেখুন। সেটিংস থেকে যেকোনো সময় ভাষা ও থিম বদলাতে পারবেন।"
    override val getStarted: String
        get() = "শুরু করুন"
    override val updateAvailableTitle: String
        get() = "নতুন ভার্সন এসেছে"
    override val updateRequiredTitle: String
        get() = "আপডেট করা প্রয়োজন"
    override val updateRequiredMessage: String
        get() = "এই ভার্সনটি আর সাপোর্টেড নয়। চালিয়ে যেতে অ্যাপটি আপডেট করুন।"
    override val updateNow: String
        get() = "আপডেট করুন"
    override val later: String
        get() = "পরে"
    override val maintenanceTitle: String
        get() = "আমরা শীঘ্রই ফিরছি"
    override val maintenanceMessage: String
        get() = "অ্যাপটির রক্ষণাবেক্ষণ চলছে। কিছুক্ষণ পর আবার চেষ্টা করুন।"
    override val maintenanceUpcomingTitle: String
        get() = "নির্ধারিত রক্ষণাবেক্ষণ"
    override fun updateAvailableMessage(version: String) = "ভার্সন $version এ নতুন উন্নতি ও সমাধান আছে।"
    override fun maintenanceEndsAt(time: String) = "আনুমানিক $time এর মধ্যে ফিরে আসবে"
    override fun maintenanceUpcomingMessage(start: String, end: String?) =
        if (end == null) "$start থেকে অ্যাপটি কিছু সময়ের জন্য বন্ধ থাকবে।" else "$start থেকে $end পর্যন্ত অ্যাপটি বন্ধ থাকবে।"
    override val account: String
        get() = "অ্যাকাউন্ট"
    override val signIn: String
        get() = "সাইন ইন"
    override val signOut: String
        get() = "সাইন আউট"
    override val createAccount: String
        get() = "অ্যাকাউন্ট খুলুন"
    override val email: String
        get() = "ইমেইল"
    override val password: String
        get() = "পাসওয়ার্ড"
    override val nameOptional: String
        get() = "নাম (ঐচ্ছিক)"
    override val showPassword: String
        get() = "পাসওয়ার্ড দেখান"
    override val hidePassword: String
        get() = "পাসওয়ার্ড লুকান"
    override val forgotPassword: String
        get() = "পাসওয়ার্ড ভুলে গেছেন? কোড দিয়ে সাইন ইন করুন"
    override val signInWithCode: String
        get() = "কোড দিয়ে সাইন ইন"
    override val signInWithCodeHint: String
        get() = "আমরা আপনার ইমেইলে ৬ অঙ্কের একটি কোড পাঠাব। পাসওয়ার্ড লাগবে না।"
    override val sendCode: String
        get() = "ইমেইলে কোড পাঠান"
    override val code: String
        get() = "৬ অঙ্কের কোড"
    override val resendCode: String
        get() = "নতুন কোড পাঠান"
    override val useAnotherEmail: String
        get() = "অন্য ইমেইল ব্যবহার করুন"
    override val noAccountYet: String
        get() = "নতুন? অ্যাকাউন্ট খুলুন"
    override val haveAccount: String
        get() = "আগে থেকেই অ্যাকাউন্ট আছে? সাইন ইন করুন"
    override val continueWithGoogle: String
        get() = "Google দিয়ে চালিয়ে যান"
    override val continueWithApple: String
        get() = "Apple দিয়ে চালিয়ে যান"
    override val orDivider: String
        get() = "অথবা"
    override val termsOfService: String
        get() = "সেবার শর্তাবলি"
    override val agreeToTerms: String
        get() = "আমি সেবার শর্তাবলি ও প্রাইভেসি পলিসি পড়েছি এবং এতে সম্মত।"
    override val errorInvalidCredentials: String
        get() = "ইমেইল বা পাসওয়ার্ড সঠিক নয়।"
    override val errorInvalidCode: String
        get() = "কোডটি ভুল বা মেয়াদ শেষ। নতুন কোড চান।"
    override val errorInvalidIdToken: String
        get() = "ওই অ্যাকাউন্ট দিয়ে সাইন ইন হয়নি। আবার চেষ্টা করুন।"
    override val errorProviderDisabled: String
        get() = "এই উপায়ে এখন সাইন ইন করা যাচ্ছে না।"
    override val errorAccountSuspended: String
        get() = "এই অ্যাকাউন্টটি স্থগিত। আমাদের সাথে যোগাযোগ করুন।"
    override val errorSignUpClosed: String
        get() = "এখন নতুন অ্যাকাউন্ট খোলা বন্ধ আছে।"
    override val errorTooManyTries: String
        get() = "অনেকবার চেষ্টা হয়েছে। কয়েক মিনিট পরে আবার চেষ্টা করুন।"
    override val errorEmailField: String
        get() = "ইমেইল ঠিকানাটি দেখুন। এতে আগে থেকে অ্যাকাউন্ট থাকলে সাইন ইন করুন।"
    override val errorPasswordField: String
        get() = "৮ থেকে ১২৮ অক্ষর ব্যবহার করুন।"
    override val errorNameField: String
        get() = "আপনার নামটি দেখুন।"
    override val errorCodeField: String
        get() = "ইমেইলে পাওয়া ৬ অঙ্কের কোডটি লিখুন।"
    override val errorTermsField: String
        get() = "অনুগ্রহ করে সেবার শর্তাবলি ও প্রাইভেসি পলিসিতে সম্মতি দিন।"
    override val sessionEndedTitle: String
        get() = "সাইন আউট হয়েছে"
    override val sessionEndedMessage: String
        get() = "আপনার সেশন শেষ হয়েছে। আবার সাইন ইন করুন।"
    override fun codeSentTo(email: String) = "$email ঠিকানায় একটি কোড পাঠানো হয়েছে। এটি ১০ মিনিট কাজ করবে।"
    override fun signedInAs(email: String) = "$email হিসেবে সাইন ইন করা আছে"
    override fun unreadNotifications(count: Int) = "নোটিফিকেশন, ${count}টি পড়া হয়নি"
    override val profile: String
        get() = "প্রোফাইল"
    override val editProfile: String
        get() = "প্রোফাইল সম্পাদনা"
    override val name: String
        get() = "নাম"
    override val save: String
        get() = "সংরক্ষণ করুন"
    override val retry: String
        get() = "আবার চেষ্টা করুন"
    override val profilePhoto: String
        get() = "প্রোফাইল ছবি"
    override val changePhoto: String
        get() = "ছবি বদলান"
    override val removePhoto: String
        get() = "ছবি সরান"
    override val changePassword: String
        get() = "পাসওয়ার্ড বদলান"
    override val setPassword: String
        get() = "পাসওয়ার্ড সেট করুন"
    override val setPasswordHint: String
        get() = "আপনার অ্যাকাউন্ট ইমেইলে পাঠানো কোড দিয়ে সাইন ইন করে। পাসওয়ার্ড দিয়েও সাইন ইন করতে একটি পাসওয়ার্ড যোগ করুন।"
    override val currentPassword: String
        get() = "বর্তমান পাসওয়ার্ড"
    override val newPassword: String
        get() = "নতুন পাসওয়ার্ড"
    override val passwordChanged: String
        get() = "পাসওয়ার্ড সংরক্ষণ হয়েছে। আপনার অন্য ডিভাইসগুলো থেকে সাইন আউট করা হয়েছে।"
    override val changeEmail: String
        get() = "ইমেইল বদলান"
    override val newEmail: String
        get() = "নতুন ইমেইল"
    override val changeEmailHint: String
        get() = "নতুন ঠিকানাটি আপনার কিনা যাচাই করতে সেখানে একটি কোড পাঠানো হবে।"
    override val emailChanged: String
        get() = "আপনার ইমেইল বদলানো হয়েছে।"
    override val deleteAccount: String
        get() = "অ্যাকাউন্ট মুছুন"
    override val deleteAccountWarning: String
        get() = "এতে আপনার অ্যাকাউন্ট, ছবি ও তথ্য চিরতরে মুছে যাবে। এটি আর ফেরানো যাবে না।"
    override val deleteAccountWithCodeHint: String
        get() = "আপনার ইমেইলে একটি কোড পাঠান, তারপর নিশ্চিত করতে কোডটি লিখুন।"
    override val deleteMyAccount: String
        get() = "আমার অ্যাকাউন্ট মুছুন"
    override val accountDeleted: String
        get() = "আপনার অ্যাকাউন্ট মুছে ফেলা হয়েছে।"
    override val signInToSeeProfile: String
        get() = "আপনার প্রোফাইল দেখতে সাইন ইন করুন।"
    override val errorCurrentPasswordField: String
        get() = "এটি আপনার বর্তমান পাসওয়ার্ড নয়।"
    override val errorEmailUnavailable: String
        get() = "এমন একটি সঠিক ইমেইল দিন যা অন্য কোনো অ্যাকাউন্ট ব্যবহার করে না।"
    override val errorPhotoField: String
        get() = "৫ MB পর্যন্ত একটি PNG, JPEG বা WebP ছবি বেছে নিন।"
    override val help: String
        get() = "সাহায্য"
    override val faqs: String
        get() = "প্রশ্ন ও উত্তর"
    override val faqsEmpty: String
        get() = "এখানে এখনো কোনো প্রশ্ন নেই।"
    override val sendFeedback: String
        get() = "মতামত পাঠান"
    override val feedbackTopic: String
        get() = "বিষয়"
    override val feedbackBug: String
        get() = "কিছু কাজ করছে না"
    override val feedbackFeature: String
        get() = "একটি আইডিয়া"
    override val feedbackQuestion: String
        get() = "একটি প্রশ্ন"
    override val feedbackComplaint: String
        get() = "একটি অভিযোগ"
    override val feedbackPraise: String
        get() = "প্রশংসা"
    override val feedbackOther: String
        get() = "অন্য কিছু"
    override val feedbackMessage: String
        get() = "আপনার বার্তা"
    override val errorFeedbackTopic: String
        get() = "একটি বিষয় বেছে নিন।"
    override val errorFeedbackMessage: String
        get() = "৫ থেকে ৫,০০০ অক্ষরের মধ্যে লিখুন।"
    override val feedbackReplyEmail: String
        get() = "উত্তরের জন্য ইমেইল (ঐচ্ছিক)"
    override val feedbackReplyEmailHint: String
        get() = "উত্তর না চাইলে খালি রাখুন।"
    override val errorFeedbackEmail: String
        get() = "সঠিক ইমেইল দিন, অথবা খালি রাখুন।"
    override val addScreenshot: String
        get() = "একটি স্ক্রিনশট যোগ করুন"
    override val removeScreenshot: String
        get() = "স্ক্রিনশট সরান"
    override val errorScreenshotField: String
        get() = "৫ MB পর্যন্ত PNG, JPEG বা WebP ছবি বেছে নিন।"
    override val feedbackSend: String
        get() = "পাঠান"
    override val feedbackSent: String
        get() = "ধন্যবাদ! আপনার বার্তা আমরা পেয়েছি।"

    override fun screenshotAdded(kilobytes: Int): String = "স্ক্রিনশট যোগ হয়েছে ($kilobytes KB)"

    override val offlineBanner: String
        get() = "আপনি অফলাইনে আছেন। সংরক্ষিত তথ্য দেখানো হচ্ছে।"

    override val warning: String
        get() = "সতর্কতা"
    override val deleteAccountConfirmTitle: String
        get() = "আপনার অ্যাকাউন্ট মুছবেন?"
    override val removePhotoConfirmTitle: String
        get() = "আপনার ছবি সরাবেন?"
    override val removePhotoConfirmMessage: String
        get() = "প্রোফাইলে ছবির বদলে একটি সাধারণ আইকন দেখাবে।"
}
