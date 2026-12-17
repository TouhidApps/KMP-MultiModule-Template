//! The text of a new project. Admins change it on the Landing page screen;
//! languages that are missing here show the default one.

use app_core::locale::{Locales, Localized};

use super::model::{Feature, LandingContent};

/// English and Bangla.
fn both(en: &str, bn: &str) -> Localized {
    Localized::new().with("en", en).with("bn", bn)
}

const FEATURES: [(&str, [&str; 2], [&str; 2]); 6] = [
    (
        "📱",
        ["Every platform", "সব প্ল্যাটফর্মে"],
        [
            "One app for Android, iOS, desktop and the web, with the same features everywhere.",
            "অ্যান্ড্রয়েড, আইওএস, ডেস্কটপ ও ওয়েবে একই অ্যাপ, সবখানে একই সুবিধা।",
        ],
    ),
    (
        "⚡",
        ["Fast and native", "দ্রুত ও সাবলীল"],
        [
            "Built with Kotlin Multiplatform and Compose, so it feels at home on each device.",
            "কটলিন মাল্টিপ্ল্যাটফর্ম ও কম্পোজ দিয়ে তৈরি, তাই প্রতিটি ডিভাইসে মানিয়ে যায়।",
        ],
    ),
    (
        "🌐",
        ["Your language", "আপনার ভাষায়"],
        [
            "Use it in English or বাংলা. More languages are easy to add.",
            "বাংলা বা ইংরেজিতে ব্যবহার করুন। আরও ভাষা যোগ করা সহজ।",
        ],
    ),
    (
        "🔔",
        ["Always up to date", "সবসময় হালনাগাদ"],
        [
            "The app tells you when a new version is out, and when an update is required.",
            "নতুন সংস্করণ এলে এবং আপডেট জরুরি হলে অ্যাপ আপনাকে জানায়।",
        ],
    ),
    (
        "🛠️",
        ["Honest about downtime", "বিরতির আগাম খবর"],
        [
            "Planned maintenance is announced in the app before it happens.",
            "রক্ষণাবেক্ষণের আগে অ্যাপেই তা জানিয়ে দেওয়া হয়।",
        ],
    ),
    (
        "🔒",
        ["Private by design", "গোপনীয়তা সবার আগে"],
        [
            "Sign-in is secure and we only keep what the app needs to work.",
            "সাইন-ইন নিরাপদ, আর অ্যাপ চালাতে যা দরকার আমরা শুধু তা-ই রাখি।",
        ],
    ),
];

impl LandingContent {
    /// In the offered languages; English when the default one is missing.
    #[must_use]
    pub fn built_in(app_name: &str, locales: &Locales) -> Self {
        let content = Self {
            hero_label: both(
                "Android · iOS · Desktop · Web",
                "অ্যান্ড্রয়েড · আইওএস · ডেস্কটপ · ওয়েব",
            ),
            hero_title: both(
                &format!("{app_name} in your pocket"),
                &format!("{app_name} আপনার পকেটে"),
            ),
            hero_subtitle: both(
                "Everything you need, on every device you use. Fast, private and always up to date.",
                "আপনার যা দরকার সবই, আপনার সব ডিভাইসে। দ্রুত, নিরাপদ ও সবসময় হালনাগাদ।",
            ),
            button_label: both("Download the app", "অ্যাপ ডাউনলোড করুন"),
            features_title: both(
                "Made for the way you use your phone",
                "আপনার প্রতিদিনের ব্যবহারের জন্য তৈরি",
            ),
            features: FEATURES
                .iter()
                .map(|(icon, title, text)| Feature {
                    icon: (*icon).to_owned(),
                    title: both(title[0], title[1]),
                    text: both(text[0], text[1]),
                })
                .collect(),
            screenshots_title: both("See it in action", "এক নজরে দেখুন"),
            steps_title: both("Up and running in minutes", "কয়েক মিনিটেই শুরু"),
            closing_title: both("Get the app", "অ্যাপটি নিন"),
            closing_text: both(
                "Free on Android and iOS. Desktop and web versions use the same account.",
                "অ্যান্ড্রয়েড ও আইওএসে বিনামূল্যে। ডেস্কটপ ও ওয়েবেও একই অ্যাকাউন্ট চলে।",
            ),
            seo_title: both(
                "Android, iOS, desktop and web",
                "অ্যান্ড্রয়েড, আইওএস, ডেস্কটপ ও ওয়েব",
            ),
            seo_description: both(
                &format!(
                    "{app_name} for Android, iOS, desktop and the web. Fast, private and always up to date."
                ),
                &format!("{app_name} অ্যান্ড্রয়েড, আইওএস, ডেস্কটপ ও ওয়েবে। দ্রুত, নিরাপদ ও সবসময় হালনাগাদ।"),
            ),
            ..Self::default()
        };
        content.in_languages(locales)
    }
}
