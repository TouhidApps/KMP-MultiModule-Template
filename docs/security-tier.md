# Security tier

**Tier: BASIC** (decided 2026-12-17, roadmap step 7.1).

**Why:** this is a template. Its features move no money and keep no
regulated data, so it uses the BASIC tier of the `kmp-security` skill:
HTTPS only, no secrets in the app, tokens in `SecureStorage`, no sensitive
logs, release hardening, tokens left out of backups, logout clears everything.
It does **not** add certificate pinning, root or jailbreak blocking, or
screenshot blocking.

**A new project must decide again.** If the app moves money or keeps
regulated financial or identity data (banking, payments, a wallet, loans,
e-KYC), change this file to HIGH and add the HIGH controls of the skill
before release.
