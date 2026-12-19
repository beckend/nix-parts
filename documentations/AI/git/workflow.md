# Git Workflow

Commit conventions and workflow with emoji standards.

## ⛔ CRITICAL RULE: NO AUTO-COMMITS

**NEVER commit or push unless explicitly told to by the user.**

- AI agents MUST NOT commit changes automatically
- AI agents MUST NOT push to remote automatically
- Wait for explicit "commit" or "push" instruction from user
- This rule supersedes all other workflow instructions
- After consent is given, and then all commits operations are done, no further commit operations are allowed, user
  consent is required.

## Commit Philosophy

**ALWAYS** create multiple small, focused commits:

```bash
# ❌ Invalid: Giant commit
git commit -m "docs, fixes, refactor, tests"

# ✅ Valid: Focused commits with emojis
git commit -m "📝 docs: add testing guide"
git commit -m "🐛 fix: resolve import error"
git commit -m "✅ test: add coverage for module"
```

## Commit Message Format

```
<emoji> <type>: <short summary>

<body optional>
```

## Emoji Standards

| Emoji | Type        | Use When             | Example                            |
| ----- | ----------- | -------------------- | ---------------------------------- |
| ✨    | `feat`      | New feature          | `✨ feat: add response caching`    |
| 🐛    | `fix`       | Bug fix              | `🐛 fix: resolve race condition`   |
| 📝    | `docs`      | Documentation        | `📝 docs: add testing patterns`    |
| ♻️    | `refactor`  | Code restructuring   | `♻️ refactor: move imports to top` |
| ✅    | `test`      | Adding tests         | `✅ test: add coverage for module` |
| 💄    | `style`     | Formatting           | `💄 style: apply cargo fmt`        |
| ⚡    | `perf`      | Performance          | `⚡ perf: optimize cache writes`   |
| 🔧    | `chore`     | Maintenance          | `🔧 chore: update dependencies`    |
| 🔒    | `security`  | Security fix         | `🔒 security: sanitize user input` |
| 🚀    | `release`   | Release/version      | `🚀 release: v1.0.0`               |
| 🗑️    | `deprecate` | Deprecation          | `🗑️ deprecate: remove old API`     |
| 🔥    | `hotfix`    | Critical fix         | `🔥 hotfix: patch memory leak`     |
| 🎨    | `ui`        | UI/styling           | `🎨 ui: update button colors`      |
| 🌐    | `i18n`      | Internationalization | `🌐 i18n: add German translations` |
| 📦    | `build`     | Build system         | `📦 build: update CI pipeline`     |
| 👷    | `ci`        | CI configuration     | `👷 ci: add lint job`              |

## Examples

```bash
# Feature
git commit -m "✨ feat: add response caching"

# Bug fix
git commit -m "🐛 fix: resolve race condition in lock handler"

# Documentation
git commit -m "📝 docs: add testing patterns guide"

# Refactor
git commit -m "♻️ refactor: move imports to top of files"

# Test
git commit -m "✅ test: add coverage for lock operations"

# Style
git commit -m "💄 style: apply cargo fmt"

# Performance
git commit -m "⚡ perf: optimize database queries"

# Chore
git commit -m "🔧 chore: update dependencies"

# Security
git commit -m "🔒 security: sanitize file paths"
```

## Pre-Commit Checklist

> See [Testing Verification](../experts/testing-verification.md) for the full checklist.

- [ ] Only related changes staged
- [ ] Commit message follows format with emoji
- [ ] User explicitly requested commit

## Workflow

```bash
# 1. Stage specific files
git add src/module/

# 2. Create focused commit with emoji (ONLY when told)
git commit -m "✨ feat: add new module"

# 3. Repeat for each logical change
git add docs/
git commit -m "📝 docs: update module docs"

# 4. Push (ONLY when told)
git push origin <branch>
```

## Split Strategy

Split commits when you have:

1. Different concerns (docs vs code)
2. Different types (features vs fixes)
3. Different scopes (multiple packages)
4. Logical units (each unit = one commit)

## DO and DON'T

### DO ✅

- Create multiple focused commits
- Use appropriate emoji for each type
- Write descriptive messages
- Stage only related changes
- Run [pre-commit checks](../experts/testing-verification.md) before committing
- Separate docs from code
- Wait for user instruction to commit/push

### DON'T ❌

- Commit without user instruction
- Push without user instruction
- Create giant commits
- Skip the emoji prefix
- Use wrong emoji for type
- Stage unrelated changes
- Skip pre-commit checks
- Use past tense ("fixed" vs "fix")
- End subject line with period

## Emoji Quick Reference

```
✨ feat      🐛 fix       📝 docs      ♻️ refactor
✅ test      💄 style     ⚡ perf      🔧 chore
🔒 security  🚀 release   🗑️ deprecate 🔥 hotfix
🎨 ui        🌐 i18n      📦 build     👷 ci
```
