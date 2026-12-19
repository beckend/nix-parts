# The one entry point for the Nix format and check workflow.
#
# Copied from nexus-trade's
# development/nix/nix-lint and improved:
#
# - CHECK is the default and mutates nothing. Upstream ran `nixfmt` in
#   place and `nixf-diagnose --auto-fix` inside a LINT, so "linting"
#   rewrote the tree; a lint has to be read-only to be CI-safe.
#   `nix-lint fix` is the explicit mode that applies every fixer
#   (nixfmt, deadnix --edit, statix fix, nixf-diagnose --auto-fix); a
#   plain `nix-lint` afterwards verifies the tree clean.
# - The full linter set: deadnix (unused declarations) and statix
#   (anti-patterns) join nixfmt and nixf-diagnose.
# - Deterministic report order: fd's walk order depends on the
#   filesystem; the file list is sorted.
# - No GNU anything beyond the toolchain: every pattern match is a bash
#   case, and sort comes from uutils-coreutils-noprefix.
#
# Exit 1 on any finding in check mode, and on files that do not parse
# in fix mode (their remaining stages are skipped: nothing downstream
# can do anything with a file that has no syntax).
{
  writeShellApplication,
  fd,
  nixfmt,
  nixf-diagnose,
  deadnix,
  statix,
  uutils-coreutils-noprefix,
}:
writeShellApplication {
  name = "nix-lint";
  runtimeInputs = [
    fd
    nixfmt
    nixf-diagnose
    deadnix
    statix
    uutils-coreutils-noprefix
  ];
  text = ''
    set -euo pipefail

    mode=check
    if [ "$#" -gt 0 ]; then
      if [ "$1" = "fix" ]; then
        mode=fix
      else
        echo "usage: nix-lint [fix]" >&2
        exit 2
      fi
    fi

    fail=0
    total=0

    # fd honors .gitignore and skips hidden directories, so .git and the
    # result/ symlinks stay out; the sort makes the report order stable.
    while IFS= read -r file; do
      total=$((total + 1))
      file_fail=0

      # nixfmt: the formatter. Check mode verifies; fix mode formats in
      # place. A file that does not parse fails and skips its remaining
      # stages, here and below.
      if [ "$mode" = fix ]; then
        if ! nixfmt "$file" 2>/dev/null; then
          echo "nixfmt: $file does not parse"
          file_fail=1
        fi
      else
        if ! nixfmt --check "$file" >/dev/null 2>&1; then
          echo "nixfmt: $file is not formatted"
          file_fail=1
        fi
      fi

      if [ "$file_fail" -eq 0 ]; then
        # deadnix: unused declarations. Report mode is silent on clean
        # files, so a non-empty report is a finding. In fix mode the
        # finding is REMOVED rather than reported, so the stage no
        # longer counts -- rerun plain nix-lint to verify.
        if [ "$mode" = fix ]; then
          deadnix --edit "$file" >/dev/null 2>&1 || true
        else
          dead_out=$(deadnix "$file" 2>&1) || true
          if [ -n "$dead_out" ]; then
            echo "$dead_out"
            file_fail=1
          fi
        fi

        # statix: Nix anti-patterns, same contract as deadnix.
        if [ "$mode" = fix ]; then
          NO_COLOR=1 statix fix "$file" >/dev/null 2>&1 || true
        else
          stat_out=$(NO_COLOR=1 statix check "$file" 2>&1) || true
          if [ -n "$stat_out" ]; then
            echo "$stat_out"
            file_fail=1
          fi
        fi

        # nixf-diagnose: semantic linting (warnings and errors only).
        # The removed-primop class is ignored -- the house choice
        # upstream. --auto-fix belongs to fix mode only.
        if [ "$mode" = fix ]; then
          NO_COLOR=1 nixf-diagnose --auto-fix -i sema-primop-removed-prefix "$file" >/dev/null 2>&1 || true
        else
          diag=$(NO_COLOR=1 nixf-diagnose -i sema-primop-removed-prefix "$file" 2>&1) || true
          # The grep the upstream version used is gone: this is a bash
          # case over the same three diagnostic classes.
          case "$diag" in
            *"[sema-"* | *"[parse-"* | *"[lint-"*) file_fail=1 ;;
          esac
          if [ "$file_fail" -eq 1 ]; then
            echo "$diag"
          fi
        fi
      fi

      if [ "$file_fail" -gt 0 ]; then
        fail=$((fail + 1))
      fi
    done < <(fd -e nix | sort)

    echo ""
    echo "nix-lint ($mode): checked $total file(s), $fail with finding(s)"

    if [ "$fail" -gt 0 ]; then
      exit 1
    fi
  '';
}
