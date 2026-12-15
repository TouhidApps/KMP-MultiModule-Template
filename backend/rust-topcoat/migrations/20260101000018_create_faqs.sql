-- FAQs (docs/features/faqs.md): questions and answers on the landing page,
-- at /faq and in the app.
--
-- Question and answer are translated: {"en": "...", "bn": "..."}. The answer
-- is Markdown in the safe subset checked by the app. `position` sets the
-- order (not unique, so two rows can swap without a conflict); `revision`
-- goes up on every save, so two admins never overwrite each other.

CREATE TABLE faqs (
    id         UUID PRIMARY KEY,
    question   JSONB       NOT NULL CHECK (jsonb_typeof(question) = 'object'),
    answer     JSONB       NOT NULL CHECK (jsonb_typeof(answer) = 'object'),
    active     BOOLEAN     NOT NULL DEFAULT TRUE,
    position   INTEGER     NOT NULL CHECK (position > 0),
    revision   INTEGER     NOT NULL DEFAULT 1 CHECK (revision > 0),
    created_at TIMESTAMPTZ NOT NULL,
    updated_at TIMESTAMPTZ NOT NULL,
    updated_by UUID        REFERENCES admins (id) ON DELETE SET NULL
);

CREATE INDEX faqs_in_order ON faqs (position, created_at);

-- Starting questions, as the landing page had them. Template text: rewrite
-- them for your app.
INSERT INTO faqs (id, question, answer, position, created_at, updated_at) VALUES
(
    '00000000-0000-7000-8000-000000000201',
    '{"en": "Is the app free?", "bn": "অ্যাপটি কি বিনামূল্যে?"}',
    '{"en": "Yes. Download it from your store and start using it right away.", "bn": "হ্যাঁ। আপনার স্টোর থেকে ডাউনলোড করুন এবং সঙ্গে সঙ্গে ব্যবহার শুরু করুন।"}',
    1, now(), now()
),
(
    '00000000-0000-7000-8000-000000000202',
    '{"en": "Which devices are supported?", "bn": "কোন কোন ডিভাইসে চলে?"}',
    '{"en": "Android phones and tablets, iPhone and iPad, Windows, macOS and Linux desktops, and modern web browsers.", "bn": "অ্যান্ড্রয়েড ফোন ও ট্যাবলেট, আইফোন ও আইপ্যাড, উইন্ডোজ, ম্যাকওএস ও লিনাক্স ডেস্কটপ, এবং আধুনিক ওয়েব ব্রাউজার।"}',
    2, now(), now()
),
(
    '00000000-0000-7000-8000-000000000203',
    '{"en": "How do I get the latest version?", "bn": "সর্বশেষ সংস্করণ কীভাবে পাব?"}',
    '{"en": "Your store updates the app automatically. If an update is required, the app shows a button that takes you to the store.", "bn": "আপনার স্টোর অ্যাপটি নিজে থেকেই আপডেট করে। আপডেট বাধ্যতামূলক হলে অ্যাপে একটি বোতাম দেখাবে, যা আপনাকে স্টোরে নিয়ে যাবে।"}',
    3, now(), now()
),
(
    '00000000-0000-7000-8000-000000000204',
    '{"en": "How is my data protected?", "bn": "আমার তথ্য কীভাবে সুরক্ষিত থাকে?"}',
    '{"en": "Connections are encrypted and access is limited to what the app needs. Read the [privacy policy](/privacy) for the details.", "bn": "সব সংযোগ এনক্রিপ্ট করা থাকে এবং অ্যাপের যা প্রয়োজন শুধু সেটুকুতেই প্রবেশাধিকার থাকে। বিস্তারিত জানতে [গোপনীয়তা নীতি](/bn/privacy) পড়ুন।"}',
    4, now(), now()
);

-- The new permissions for the built-in roles (the Owner has all already).
INSERT INTO admin_role_permissions (role_id, permission) VALUES
    ('00000000-0000-7000-8000-000000000002', 'faqs.view'),
    ('00000000-0000-7000-8000-000000000002', 'faqs.manage'),
    ('00000000-0000-7000-8000-000000000003', 'faqs.view');
