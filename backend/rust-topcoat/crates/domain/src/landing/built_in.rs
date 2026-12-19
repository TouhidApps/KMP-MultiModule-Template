//! The text of a new project. Admins change it on the Landing page screen;
//! languages that are missing here show the default one.

use app_core::locale::{Locales, Localized};

use super::model::{Detail, Feature, LandingContent, Stat, Step};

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

/// A text in English, then in Bangla.
type Pair = [&'static str; 2];

/// One built-in detail row: title, text and its points.
type DetailText = (Pair, Pair, [Pair; 3]);

/// "How it works": title, text; English then Bangla.
const STEPS: [(Pair, Pair); 3] = [
    (
        ["Download the app", "অ্যাপ ডাউনলোড করুন"],
        [
            "Get it from Google Play or the App Store, or open it on the web.",
            "গুগল প্লে বা অ্যাপ স্টোর থেকে নামিয়ে নিন, অথবা ওয়েবেই খুলুন।",
        ],
    ),
    (
        ["Create your account", "অ্যাকাউন্ট খুলুন"],
        [
            "Sign up with your email address. It takes less than a minute.",
            "ইমেইল ঠিকানা দিয়ে সাইন আপ করুন। এক মিনিটও লাগে না।",
        ],
    ),
    (
        ["Start using it", "ব্যবহার শুরু করুন"],
        [
            "Everything is ready, and your account works on every device you use.",
            "সব প্রস্তুত, আর আপনার অ্যাকাউন্ট আপনার সব ডিভাইসে চলে।",
        ],
    ),
];

/// The numbers band: value, label; English then Bangla.
const STATS: [(Pair, Pair); 3] = [
    (
        ["4", "৪"],
        [
            "platforms: Android, iOS, desktop and web",
            "প্ল্যাটফর্ম: অ্যান্ড্রয়েড, আইওএস, ডেস্কটপ ও ওয়েব",
        ],
    ),
    (
        ["2", "২"],
        ["languages: English and বাংলা", "ভাষা: বাংলা ও ইংরেজি"],
    ),
    (
        ["1", "১"],
        ["account for every device", "অ্যাকাউন্টেই সব ডিভাইস"],
    ),
];

/// "Why people choose it": title, text, three points; English then Bangla.
const DETAILS: [DetailText; 3] = [
    (
        ["Pick up where you left off", "যেখানে থেমেছিলেন, সেখান থেকেই"],
        [
            "Start on your phone and carry on from your laptop. Your account and settings follow you to every device.",
            "ফোনে শুরু করে ল্যাপটপে চালিয়ে যান। আপনার অ্যাকাউন্ট ও সেটিংস সব ডিভাইসে আপনার সঙ্গে থাকে।",
        ],
        [
            [
                "One account on Android, iOS, desktop and web",
                "অ্যান্ড্রয়েড, আইওএস, ডেস্কটপ ও ওয়েবে একই অ্যাকাউন্ট",
            ],
            [
                "Made for phones, tablets and big screens",
                "ফোন, ট্যাবলেট ও বড় স্ক্রিনের জন্য তৈরি",
            ],
            [
                "In English or বাংলা, as you like",
                "বাংলা বা ইংরেজি, যেটা আপনার পছন্দ",
            ],
        ],
    ),
    (
        ["Always know what is going on", "সব খবর সময়মতো"],
        [
            "Notices, notifications and update alerts keep you informed, without flooding you.",
            "নোটিস, নোটিফিকেশন ও আপডেটের খবর আপনাকে জানিয়ে রাখে, অযথা বিরক্ত না করে।",
        ],
        [
            ["News and tips inside the app", "অ্যাপের ভেতরেই খবর ও পরামর্শ"],
            [
                "A heads-up before planned maintenance",
                "রক্ষণাবেক্ষণের আগেই আগাম খবর",
            ],
            [
                "A reminder when a new version is out",
                "নতুন সংস্করণ এলে মনে করিয়ে দেওয়া",
            ],
        ],
    ),
    (
        ["Your data, handled with care", "আপনার তথ্য যত্নে থাকে"],
        [
            "Secure sign-in, clear terms and only the data the app needs to work.",
            "নিরাপদ সাইন-ইন, পরিষ্কার শর্তাবলি, আর অ্যাপ চালাতে যতটুকু তথ্য দরকার শুধু ততটুকুই।",
        ],
        [
            ["Secure sign-in", "নিরাপদ সাইন-ইন"],
            [
                "A privacy policy and terms you can read any time",
                "গোপনীয়তা নীতি ও শর্তাবলি যেকোনো সময় পড়া যায়",
            ],
            [
                "You choose which cookies the website may use",
                "ওয়েবসাইট কোন কুকি ব্যবহার করবে, তা আপনিই ঠিক করেন",
            ],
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
            // The app's lowest versions: `android-minSdk` 24 and
            // `IPHONEOS_DEPLOYMENT_TARGET` 18.2.
            hero_note: both(
                "Android 7.0 or later · iOS 18.2 or later · Desktop and web",
                "অ্যান্ড্রয়েড ৭.০ বা পরের · আইওএস ১৮.২ বা পরের · ডেস্কটপ ও ওয়েব",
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
            steps: STEPS
                .iter()
                .map(|(title, text)| Step {
                    title: both(title[0], title[1]),
                    text: both(text[0], text[1]),
                })
                .collect(),
            stats: STATS
                .iter()
                .map(|(value, label)| Stat {
                    value: both(value[0], value[1]),
                    label: both(label[0], label[1]),
                })
                .collect(),
            details_title: both(
                &format!("Why people choose {app_name}"),
                &format!("কেন সবাই {app_name} বেছে নেয়"),
            ),
            details: DETAILS
                .iter()
                .map(|(title, text, points)| Detail {
                    title: both(title[0], title[1]),
                    text: both(text[0], text[1]),
                    points: points
                        .iter()
                        .map(|point| both(point[0], point[1]))
                        .collect(),
                    ..Detail::default()
                })
                .collect(),
            cta_title: both("Ready to get started?", "শুরু করতে প্রস্তুত?"),
            cta_text: both(
                "Download the app today. Have a question first? We are happy to help.",
                "আজই অ্যাপটি ডাউনলোড করুন। আগে কিছু জানতে চান? আমরা সাহায্য করতে প্রস্তুত।",
            ),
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
