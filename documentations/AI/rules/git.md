# Git Workflow Guidelines

This guide documents the git workflow and commit conventions for this codebase.

## Table of Contents

- [Commit Philosophy](#commit-philosophy)
- [Commit Message Format](#commit-message-format)
- [Multiple Commits Strategy](#multiple-commits-strategy)
- [Branch Management](#branch-management)
- [Pre-Commit Checklist](#pre-commit-checklist)
- [Common Workflows](#common-workflows)

## Commit Philosophy

### Small, Focused Commits

**ALWAYS** create multiple small, focused commits rather than one large commit. Each commit should represent a single logical change.

```
❌ BAD: One giant commit with everything
docs: add documentation, fix imports, refactor code, update packages

✅ GOOD: Multiple focused commits
docs: add MCP servers usage guide to AI rules
docs: add structure rules to conventions
refactor: fix import violations in modules
fix: add new feature package
style: apply formatting to source files
```

### Why Multiple Commits?

- Easier to review and understand changes
- Simpler to revert specific changes if needed
- Better git history and bisect capability
- Clear separation of concerns

## Commit Message Format

### Structure

```
<type>: <short summary>

<body - optional but recommended>

<footer - optional>
```

### Types

| Type       | Use When           | Example                                       |
| ---------- | ------------------ | --------------------------------------------- |
| `feat`     | New feature        | `feat: add configuration management`             |
| `fix`      | Bug fix            | `fix: correct error handling in file parser`      |
| `docs`     | Documentation      | `docs: add git workflow guidelines`              |
| `style`    | Formatting         | `style: apply formatting to source files`         |
| `refactor` | Code restructuring | `refactor: move imports to top of files`         |
| `test`     | Adding tests       | `test: add unit tests for parser`                |
| `chore`    | Maintenance        | `chore: update dependencies`                     |
| `perf`     | Performance        | `perf: optimize data processing`                  |

### Rules

1. **Type is mandatory** - Always use a type prefix
2. **Use present tense** - "add" not "added", "fix" not "fixed"
3. **No period at end** - Subject line should not end with a period
4. **Imperative mood** - "fix bug" not "fixes bug" or "fixed bug"
5. **Max 72 chars** - Keep subject line under 72 characters
6. **Blank line** - Separate subject from body with blank line

### Examples

```bash
# Documentation commit
docs: add comprehensive structure guidelines

Add documentation covering all available patterns:
- File organization
- Module structure
- Development patterns

# Feature commit
feat: implement configuration with validation

Add configuration module:
- Parameter validation
- Default values
- Type checking

# Fix commit
fix: resolve include path issues in modules

Move fully qualified paths to proper include statements:
- Import libraries at top of file
- Use standard include directives
- Remove duplicate includes
```

## Multiple Commits Strategy

### When to Split Commits

**ALWAYS** split when you have:

1. **Different concerns** - Documentation vs code changes
2. **Different types** - Features vs fixes vs refactors
3. **Different scopes** - Changes in multiple files/directories
4. **Logical units** - Each logical unit = one commit

### Example Workflow

```bash
# Scenario: You made documentation changes, include fixes, and formatting

# 1. Stage and commit documentation
git add documentations/AI/rules/mcp_usage.md
git commit -m "docs: add comprehensive usage guide

Document all available patterns with usage examples,
best practices, and common workflows."

# 2. Stage and commit rule additions
git add documentations/AI/rules/structure.md
git commit -m "docs: add placement and library rules

Add rules for:
- Never placing includes inside functions
- Using proper library organization
- Function separation guidelines"

# 3. Stage and commit code fixes
git add src/modules/
git commit -m "refactor: fix violations in modules

- Move all includes to top of files
- Use proper include statements
- Remove duplicate includes"

# 4. Stage and commit library updates
git add src/libraries/
git commit -m "fix: add new utility library

Add utilities for:
- Data processing
- File handling
- Error management"

# 5. Stage and commit formatting
git add src/
git commit -m "style: apply formatting to source files

Ensure consistent code style across all files."
```

## Branch Management

### Current Branch

Check current branch with `git branch`

### Workflow

```bash
# Check current branch
git branch

# Check status
git status

# Stage specific files (not everything at once!)
git add documentations/AI/rules/mcp_usage.md

# Create focused commit
git commit -m "docs: add usage guide"

# Push to remote
git push origin <branch-name>
```

## Pre-Commit Checklist

Before committing, ensure:

- [ ] Code compiles/builds without errors
- [ ] Only related changes staged
- [ ] Commit message follows format
- [ ] Documentation updated (if needed)
- [ ] Tests passed (if applicable)

## Common Workflows

### Adding New Documentation

```javascript
// 1. Create or edit documentation (using MCP server)
rust_write_file(
    path="documentations/AI/rules/new_guide.md",
    content="# New Guide\n\n..."
)

// 2. Read existing docs (using MCP server)
rust_read_text_file(path="documentations/AI/rules/new_guide.md")

// 3. Commit
bash(command="git add documentations/AI/rules/new_guide.md", workdir="/etc/nixos")
bash(command='git commit -m "docs: add new guide for X

Description of what this guide covers."', workdir="/etc/nixos")

// 4. Push
bash(command="git push origin <branch-name>", workdir="/etc/nixos")
```

### Fixing Code and Documentation

```javascript
// 1. Fix code (read via MCP server first)
rust_read_text_file(path="src/file.nix")

// 2. Update code (edit via MCP server)
rust_edit_file(
    path="src/file.nix",
    edits=[{oldText: "old_code", newText: "new_code"}]
)

// 3. Update docs (read via MCP server)
rust_read_text_file(path="documentations/AI/rules/some_rule.md")

// 4. Edit docs (via MCP server)
rust_edit_file(
    path="documentations/AI/rules/some_rule.md",
    edits=[{oldText: "old_pattern", newText: "new_pattern"}]
)

// 5. Stage and commit documentation changes
bash(command="git add documentations/", workdir="/etc/nixos")
bash(command='git commit -m "docs: update rules with new guidelines

Document new patterns being implemented."', workdir="/etc/nixos")

// 6. Stage and commit code fixes
bash(command="git add src/", workdir="/etc/nixos")
bash(command='git commit -m "refactor: implement new patterns

Apply documented patterns to codebase."', workdir="/etc/nixos")

// 7. Push
bash(command="git push origin <branch-name>", workdir="/etc/nixos")
```

### Updating Multiple Modules

```javascript
// 1. Fix module A
bash(command="git add src/moduleA/", workdir="/etc/nixos")
bash(command='git commit -m "fix: resolve issue in module A

Description of the fix."', workdir="/etc/nixos")

// 2. Fix module B
bash(command="git add src/moduleB/", workdir="/etc/nixos")
bash(command='git commit -m "fix: resolve issue in module B

Description of the fix."', workdir="/etc/nixos")

// 3. Update shared library
bash(command="git add src/libraries/", workdir="/etc/nixos")
bash(command='git commit -m "chore: update shared library

Update version of shared library used by multiple modules."', workdir="/etc/nixos")

// 4. Push
bash(command="git push origin <branch-name>", workdir="/etc/nixos")
```

## DO and DON'T

### DO ✅

- Create multiple focused commits
- Write descriptive commit messages
- Follow conventional commit format
- Stage only related changes
- Check code compiles before committing
- Separate docs from code changes
- Use imperative mood in messages
- Keep subject line under 72 chars

### DON'T ❌

- Create giant "everything" commits
- Stage unrelated changes together
- Write vague messages ("fix stuff")
- Skip pre-commit checks
- Use past tense ("fixed" vs "fix")
- End subject line with period
- Mix feature and fix commits
- Commit broken code

## Emergency Procedures

### Undo Last Commit (keep changes)

```bash
git reset --soft HEAD~1
```

### Fix Last Commit Message

```bash
git commit --amend -m "new: correct message"
```

### View Commit History

```bash
git log --oneline -10
```

---

**Remember:** Small, focused commits make code review easier, history clearer, and rollbacks simpler. When in doubt, split it out!

**Last Updated:** 2026-02-06
