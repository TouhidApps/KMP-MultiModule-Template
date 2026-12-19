//! The website's own words around what admins write: the menu, the footer
//! and the landing page's labels, in English and Bangla. Add a language by
//! adding a [`SiteTexts`] to [`ALL`]; one without texts shows English.

use super::theme_view::{ENGLISH_THEME, ThemeLabels};

/// The fixed words of the public site in one language.
#[derive(Debug)]
pub struct SiteTexts {
    pub lang: &'static str,
    // Menu and footer.
    pub features: &'static str,
    pub download: &'static str,
    pub faq: &'static str,
    pub contact: &'static str,
    pub get_the_app: &'static str,
    pub sections: &'static str,
    pub more: &'static str,
    pub contact_us: &'static str,
    pub privacy: &'static str,
    pub terms: &'static str,
    /// After "© {app name}. ".
    pub rights: &'static str,
    /// Footer column headings.
    pub the_app: &'static str,
    pub help: &'static str,
    pub legal: &'static str,
    /// After the app's name, in the footer while there is no About text.
    pub works_everywhere: &'static str,
    /// The store names are used on the page.
    pub google_play_trademark: &'static str,
    pub app_store_trademark: &'static str,
    /// The language menu's label.
    pub language: &'static str,
    /// The System / Light / Dark switch in the footer.
    pub theme: ThemeLabels,
    // Landing page.
    pub see_what_it_does: &'static str,
    pub get_started: &'static str,
    pub how_it_works: &'static str,
    /// Above the detail rows.
    pub why_it: &'static str,
    /// The numbers band's name for screen readers.
    pub at_a_glance: &'static str,
    pub screenshots: &'static str,
    pub questions: &'static str,
    pub all_questions: &'static str,
    /// `/faq`'s description for search engines; `{app}` is the app's name.
    pub faq_description: &'static str,
    pub no_questions: &'static str,
    pub coming_soon: &'static str,
    /// The small line above each store's name: Google Play, then App Store.
    pub store_lines: [&'static str; 2],
    // Cookies.
    pub cookie_settings: &'static str,
    pub consent_question: &'static str,
    pub accept: &'static str,
    pub reject: &'static str,
    pub cookies_title: &'static str,
    pub cookies_description: &'static str,
    pub cookies_only_needed: &'static str,
    pub essential_title: &'static str,
    pub essential_text: &'static str,
    pub analytics_title: &'static str,
    pub analytics_text: &'static str,
    pub chose_accept: &'static str,
    pub chose_reject: &'static str,
    pub privacy_signal: &'static str,
    pub not_chosen: &'static str,
}

const ENGLISH: SiteTexts = SiteTexts {
    lang: "en",
    features: "Features",
    download: "Download",
    faq: "FAQ",
    contact: "Contact",
    get_the_app: "Get the app",
    sections: "Sections",
    more: "More",
    contact_us: "Contact us",
    privacy: "Privacy policy",
    terms: "Terms of service",
    rights: "All rights reserved.",
    the_app: "The app",
    help: "Help",
    legal: "Legal",
    works_everywhere: "works on Android, iOS, desktop and the web.",
    google_play_trademark: "Google Play is a trademark of Google LLC.",
    app_store_trademark: "App Store is a trademark of Apple Inc.",
    language: "Language",
    theme: ENGLISH_THEME,
    see_what_it_does: "See what it does",
    get_started: "Get started",
    how_it_works: "How it works",
    why_it: "Why choose it",
    at_a_glance: "At a glance",
    screenshots: "Screenshots",
    questions: "Questions and answers",
    all_questions: "See all questions",
    faq_description: "Answers to common questions about {app}.",
    no_questions: "No questions yet. Check back soon.",
    coming_soon: "Coming soon",
    store_lines: ["Get it on", "Download on the"],
    cookie_settings: "Cookie settings",
    consent_question: "We use the cookies this site needs to work. May we also use analytics cookies (Google Analytics) to see how the site is used?",
    accept: "Accept analytics",
    reject: "Reject",
    cookies_title: "Cookies",
    cookies_description: "Which cookies this site uses, and your choice.",
    cookies_only_needed: "This site only uses cookies it needs to work, so there is nothing to choose.",
    essential_title: "Needed to work",
    essential_text: "Remember your cookie choice, and keep admins signed in. They are always on and are not used to follow you.",
    analytics_title: "Analytics",
    analytics_text: "Google Analytics, to see how the site is used. Only with your consent; Google's code is not loaded otherwise.",
    chose_accept: "You accepted analytics cookies.",
    chose_reject: "You rejected analytics cookies.",
    privacy_signal: "Your browser asks sites not to track you (Global Privacy Control), so analytics stays off unless you accept it here.",
    not_chosen: "You haven't chosen yet, so analytics is off.",
};

const BANGLA: SiteTexts = SiteTexts {
    lang: "bn",
    features: "ফিচার",
    download: "ডাউনলোড",
    faq: "প্রশ্নোত্তর",
    contact: "যোগাযোগ",
    get_the_app: "অ্যাপটি নিন",
    sections: "অংশ",
    more: "আরও",
    contact_us: "যোগাযোগ করুন",
    privacy: "গোপনীয়তা নীতি",
    terms: "ব্যবহারের শর্তাবলি",
    rights: "সর্বস্বত্ব সংরক্ষিত।",
    the_app: "অ্যাপ",
    help: "সাহায্য",
    legal: "আইনি তথ্য",
    works_everywhere: "চলে অ্যান্ড্রয়েড, আইওএস, ডেস্কটপ ও ওয়েবে।",
    google_play_trademark: "Google Play হলো Google LLC-এর ট্রেডমার্ক।",
    app_store_trademark: "App Store হলো Apple Inc.-এর ট্রেডমার্ক।",
    language: "ভাষা",
    theme: ThemeLabels {
        theme: "থিম",
        system: "সিস্টেম",
        light: "লাইট",
        dark: "ডার্ক",
    },
    see_what_it_does: "কী করে দেখুন",
    get_started: "শুরু করুন",
    how_it_works: "যেভাবে কাজ করে",
    why_it: "কেন বেছে নেবেন",
    at_a_glance: "এক নজরে",
    screenshots: "স্ক্রিনশট",
    questions: "প্রশ্ন ও উত্তর",
    all_questions: "সব প্রশ্ন দেখুন",
    faq_description: "{app} সম্পর্কে সাধারণ প্রশ্নের উত্তর।",
    no_questions: "এখনো কোনো প্রশ্ন নেই। পরে আবার দেখুন।",
    coming_soon: "শীঘ্রই আসছে",
    store_lines: ["পাওয়া যাবে", "ডাউনলোড করুন"],
    cookie_settings: "কুকি সেটিংস",
    consent_question: "সাইটটি চালাতে দরকারি কুকি আমরা ব্যবহার করি। সাইটটি কীভাবে ব্যবহার হয় তা বুঝতে অ্যানালিটিক্স কুকিও (Google Analytics) ব্যবহার করতে পারি?",
    accept: "গ্রহণ করুন",
    reject: "প্রত্যাখ্যান করুন",
    cookies_title: "কুকি",
    cookies_description: "এই সাইট কোন কুকি ব্যবহার করে, এবং আপনার পছন্দ।",
    cookies_only_needed: "এই সাইট শুধু চলার জন্য দরকারি কুকি ব্যবহার করে, তাই কিছু বেছে নিতে হবে না।",
    essential_title: "চলার জন্য দরকারি",
    essential_text: "আপনার কুকি পছন্দ মনে রাখে, এবং অ্যাডমিনদের সাইন-ইন রাখে। এগুলো সবসময় চালু থাকে, আপনাকে অনুসরণ করতে ব্যবহার হয় না।",
    analytics_title: "অ্যানালিটিক্স",
    analytics_text: "Google Analytics, সাইটটি কীভাবে ব্যবহার হয় তা দেখতে। শুধু আপনার সম্মতিতে; নইলে Google-এর কোড লোড হয় না।",
    chose_accept: "আপনি অ্যানালিটিক্স কুকি গ্রহণ করেছেন।",
    chose_reject: "আপনি অ্যানালিটিক্স কুকি প্রত্যাখ্যান করেছেন।",
    privacy_signal: "আপনার ব্রাউজার সাইটগুলোকে আপনাকে ট্র্যাক না করতে বলে (Global Privacy Control), তাই এখানে গ্রহণ না করলে অ্যানালিটিক্স বন্ধ থাকবে।",
    not_chosen: "আপনি এখনো বেছে নেননি, তাই অ্যানালিটিক্স বন্ধ।",
};

const ALL: [&SiteTexts; 2] = [&ENGLISH, &BANGLA];

/// The words for `lang`, or English when the site has none in it.
#[must_use]
pub fn site_texts(lang: &str) -> &'static SiteTexts {
    ALL.into_iter()
        .find(|texts| texts.lang == lang)
        .unwrap_or(&ENGLISH)
}

/// Whether the site's words are written in `lang` (not English instead).
#[must_use]
pub fn has_site_texts(lang: &str) -> bool {
    ALL.iter().any(|texts| texts.lang == lang)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_language_without_words_shows_english() {
        assert_eq!(site_texts("bn").faq, "প্রশ্নোত্তর");
        assert_eq!(site_texts("fil").faq, "FAQ");
    }
}
