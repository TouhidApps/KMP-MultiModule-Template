//! The website's own words around what admins write: the menu, the footer
//! and the landing page's labels, in English and Bangla. Add a language by
//! adding a [`SiteTexts`] to [`ALL`]; one without texts shows English.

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
    /// The language menu's label.
    pub language: &'static str,
    // Landing page.
    pub see_what_it_does: &'static str,
    pub get_started: &'static str,
    pub how_it_works: &'static str,
    pub screenshots: &'static str,
    pub questions: &'static str,
    pub all_questions: &'static str,
    /// `/faq`'s description for search engines; `{app}` is the app's name.
    pub faq_description: &'static str,
    pub no_questions: &'static str,
    pub coming_soon: &'static str,
    /// The small line above each store's name: Google Play, then App Store.
    pub store_lines: [&'static str; 2],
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
    language: "Language",
    see_what_it_does: "See what it does",
    get_started: "Get started",
    how_it_works: "How it works",
    screenshots: "Screenshots",
    questions: "Questions and answers",
    all_questions: "See all questions",
    faq_description: "Answers to common questions about {app}.",
    no_questions: "No questions yet. Check back soon.",
    coming_soon: "Coming soon",
    store_lines: ["Get it on", "Download on the"],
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
    language: "ভাষা",
    see_what_it_does: "কী করে দেখুন",
    get_started: "শুরু করুন",
    how_it_works: "যেভাবে কাজ করে",
    screenshots: "স্ক্রিনশট",
    questions: "প্রশ্ন ও উত্তর",
    all_questions: "সব প্রশ্ন দেখুন",
    faq_description: "{app} সম্পর্কে সাধারণ প্রশ্নের উত্তর।",
    no_questions: "এখনো কোনো প্রশ্ন নেই। পরে আবার দেখুন।",
    coming_soon: "শীঘ্রই আসছে",
    store_lines: ["পাওয়া যাবে", "ডাউনলোড করুন"],
};

const ALL: [&SiteTexts; 2] = [&ENGLISH, &BANGLA];

/// The words for `lang`, or English when the site has none in it.
#[must_use]
pub fn site_texts(lang: &str) -> &'static SiteTexts {
    ALL.into_iter()
        .find(|texts| texts.lang == lang)
        .unwrap_or(&ENGLISH)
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
