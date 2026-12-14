# Project rules
- Before any work, use the matching skill in .claude/skills/.
- New feature: kmp-feature-scaffold. Architecture: kmp-clean-architecture.
- Always use TDD, MVI, the core/feature module layout, and UAT/PROD environments.
- Never upload to the stores or Firebase without explicit confirmation from the user.
- After every change, end the reply with the changed files and the new files (paths from the repo root), from `git status`, even when only one file changed.
- Template roadmap and its status: `docs/ROADMAP.md`. Each built feature has a page in `docs/features/`; read it before changing that feature, and update it (and the roadmap status) in the same change.
- Backend templates live in `backend/<stack>/`; run them with Docker Compose.
