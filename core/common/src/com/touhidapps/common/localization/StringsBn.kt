package com.touhidapps.common.localization

object StringsBn : Strings {
    override val appName: String
        get() = "KMP মাল্টি মডিউল টেম্পলেট"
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
}
