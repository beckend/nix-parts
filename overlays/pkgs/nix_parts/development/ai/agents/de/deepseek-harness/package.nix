{
  callPackage,
  writeShellApplication,
  writeText,
  bun,
  fetchurl,
  patch,
  lib,
}:

let
  # dsh's native addon cannot introspect nixpkgs' nodejs, so it runs on the
  # upstream binary build. Sibling overlay packages are not top-level
  # attributes, so it is resolved by path rather than by argument.
  nodejs-official = callPackage ../../../../we/no/nodejs-official/package.nix { };

  # Pinned, not `@latest`: the patches in patches/ rewrite the published
  # bundles and would silently stop matching on the next upstream release.
  # 0.4.1-alpha.2 is the newest release published anywhere -- the `alpha`
  # dist-tag points at it, and the `latest` and `next` tags trail at
  # 0.4.0-rc.2.
  #
  # The pin is not only the harness version: it decides which CORDIS the
  # harness runs against. The `~` range is the thing to watch rather than the
  # version: a harness published BEFORE the cordis it declares resolves onto a
  # cordis upstream never tested it against, and the skew shows up as a
  # broken handler rather than as an install error -- 0.2.2-alpha.2 declared
  # `~4.0.6-alpha.1` and was published three hours after cordis
  # 4.0.6-alpha.1, but cordis 4.0.6-alpha.2 landed later still, so the range
  # resolved onto a cordis whose waterfall dropped one argument while
  # dsh-app-boot's `internal/update` handler still took three
  # (`(config, _, next)`): `next` was undefined and every settings write died
  # with "next is not a function". The preview notice's acknowledgement is a
  # settings write, so the notice could not be dismissed.
  #
  # 0.4.1-alpha.2 declares `~4.3.1-alpha.3`, which semver-expands to
  # `>=4.3.1-alpha.3 <4.4.0`. Cordis 4.3.1-alpha.3 -- the one version in
  # that range so far -- was published on 2027-01-01 09:25, which is BEFORE
  # the harness itself (2027-01-01 10:23), so the ordering the line has
  # always relied on -- cordis first, then the harness -- holds. A range
  # that names a prerelease tuple resolves onto its later prereleases too,
  # so a future cordis 4.3.1-alpha.4 or a stable 4.3.1 WILL satisfy it and
  # drift; that is the thing to re-check on the next bump.
  #
  # The plugin siblings moved in step (cordis-plugin-loader 1.3.1-alpha.3,
  # cordis 4.3.1-alpha.3, cordis-plugin-timer 1.4.1-alpha.3,
  # cordis-plugin-include 1.3.1-alpha.3, schemastery 3.21.1-alpha.3 --
  # published in that order, all ahead of the harness), and the pristine
  # tree resolves exactly those, so the whole cordis family is the one
  # 0.4.1-alpha.2 was built against.
  #
  # The patch set in patches/ is a diff against the PRISTINE bundles of the
  # pinned release, so every patch is re-checked against this release's
  # bundles on this bump.
  dsh-version = "0.4.1-alpha.2";

  # The upstream tarball is fetched at BUILD time and pinned by hash, so the
  # artifact the wrapper installs is the one nix verified byte for byte --
  # not whatever the registry happens to serve at install time. The hash
  # follows the house pattern of the other npm-backed packages in this overlay
  # (see ../mcp/pl/playwright-mcp/package.nix): sha256 over the raw .tgz.
  #
  # This is the one thing a version bump must change, so it is the one thing
  # a build can check: a bump that forgets it fails HERE, loudly, instead of
  # silently installing an unpinned artifact at runtime. To bump: set the hash
  # below to `lib.fakeHash` (the dummy
  # `sha256-AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA=`), build, and copy
  # the `got:` hash the build reports back into it.
  #
  # Only the top-level package is pinned HERE. The transitive dependencies are
  # resolved by bun from the registry at install time, because the patches
  # below target several of them -- so their versions are whatever the
  # harness's own declared ranges resolve to, and the harness's pin above is
  # what keeps that set in step with the build it was made against (see the
  # cordis note above).
  dsh-tarball = fetchurl {
    url = "https://registry.npmjs.org/@deepseek-ai/dsh/-/dsh-${dsh-version}.tgz";
    hash = "sha256-hwtlO5hPAt83b1zn2f+ikl2Y9mke/5izyDDmzHzSbG8=";
  };
  dsh-tarball-name = "dsh-${dsh-version}.tgz";

  # The patch set. Every patch lives in a file under patches/, one folder per
  # category, and the files are imported here. The wrapper below knows HOW to
  # apply a step and never which steps exist: this expression is the only
  # place that knows the patch set.
  patch-set = import ./patches;

  # The patch set's identity: the sha256 of its own JSON.
  #
  # A patch is a diff against the PRISTINE bundle, so it cannot be applied to a
  # tree that already carries an earlier patch -- the bytes it matches are gone.
  # The wrapper therefore records this identity in the install tree and
  # reinstalls the tree when it changes, so a changed patch set always reaches
  # a tree that carries the old one. The reinstall is offline: the tarball is
  # in the store and the dependencies are in the bun cache.
  patch-set-id = builtins.hashFile "sha256" (writeText "patch-set.json" (builtins.toJSON patch-set))
  .outPath;

  # A diff is applied by the `patch` tool at RUN time, so its payload has to
  # exist as a file the wrapper can read: each diff becomes one store file,
  # named after the patch and the step so two steps of one patch do not
  # collide.
  sanitize = s: builtins.replaceStrings [ "/" ] [ "-" ] s;

  # The wrapper quotes its arguments with single quotes. A payload that
  # contains one is ESCAPED rather than refused: a diff that touches an
  # upstream line carrying an apostrophe -- a comment, a message -- is
  # ordinary, and refusing it would make such a patch unbuildable. The
  # escape closes the quoted run, emits one literal quote and reopens it,
  # so `'\''` inside the quoted argument is the apostrophe itself.
  quote = s: "'${builtins.replaceStrings [ "'" ] [ "'\\''" ] s}'";

  expects = list: builtins.concatStringsSep " " (map quote list);

  # One bash call per step.
  #
  # A step's LITERAL text -- a pattern, a replacement, a string that must be
  # gone, or the text a diff must leave behind -- is single-quoted so that a
  # `$` or a backtick inside it stays a `$` or a backtick. That is what
  # shellcheck warns about in a single-quoted string (SC2016), so the warning
  # is a false positive on these calls and is silenced on the ones it applies
  # to. A diff step carries a store path as well as that text, so it needs
  # the exemption too: llm/tool-failure-informs asserts the text of a tool
  # result the agent reads, which holds a `$` and a backtick.
  step-calls = builtins.concatStringsSep "" (
    builtins.concatLists (
      map (
        p:
        builtins.genList (
          i:
          let
            step = builtins.elemAt p.steps i;
            call =
              if step.kind == "diff" then
                "# shellcheck disable=SC2016\n    apply_diff ${quote p.name} ${quote step.target} ${quote (writeText "${sanitize p.name}-${toString i}.patch" step.diff).outPath} ${expects step.expect}"
              else if step.kind == "replace" then
                "# shellcheck disable=SC2016\n    apply_replace ${quote p.name} ${quote step.target} ${quote step.needle} ${quote step.replacement} ${
                  quote (if (step.global or false) then "global" else "single")
                } ${expects step.expect}"
              else
                "# shellcheck disable=SC2016\n    apply_verify ${quote p.name} ${expects step.absent}";
          in
          "    ${call}\n"
        ) (builtins.length p.steps)
      ) patch-set
    )
  );

  # The diff payloads, as store paths. They are named in the wrapper's text,
  # but naming a path is not a reference the garbage collector follows, so
  # they are also listed as runtime inputs to keep them alive.
  diff-files = builtins.concatLists (
    map (
      p:
      builtins.concatLists (
        builtins.genList (
          i:
          let
            step = builtins.elemAt p.steps i;
          in
          if step.kind == "diff" then
            [ (writeText "${sanitize p.name}-${toString i}.patch" step.diff) ]
          else
            [ ]
        ) (builtins.length p.steps)
      )
    ) patch-set
  );
in
writeShellApplication {
  name = "dsh";
  # `patch` is the tool the diff steps run; it is not assumed to be on the
  # PATH of whatever shell the harness is launched from.
  runtimeInputs = [
    bun
    patch
  ]
  ++ diff-files;
  text = ''
        export PATH="${nodejs-official}/bin:$PATH"

        # Own cache directory, used as the install root below rather than as a bun
        # cache: see the note on `bun add` for why `bun x` cannot host a patch.
        export BUN_INSTALL_CACHE_DIR="''${XDG_CACHE_HOME:-$HOME/.cache}/dsh/bun"
        dsh_install="$BUN_INSTALL_CACHE_DIR/install"

        # `bun add` into a directory this wrapper owns, not `bun x`. `bun x` has no
        # stable install location to patch: against a warm cache it materialises
        # packages under $BUN_INSTALL_CACHE_DIR as `<pkg>@<version>@@@1/`, against a
        # cold one it ignores that variable and unpacks into a per-spec temp tree
        # under $TMPDIR/bunx-<uid>-<scope>/<pkg>@<spec>/node_modules/ -- and a cold
        # `bun x` re-extracts on the next invocation, discarding whatever was
        # patched in between. That made the patch a no-op on a fresh machine's
        # first run. One `bun add` into a fixed tree installs once, keeps the patch,
        # and gives the patch a path it can name exactly.
        #
        # Installed once per *version*, not once per machine: the binary's mere
        # existence says nothing about which release it is, so a bumped pin would
        # never reach an existing cache and the bump would be inert everywhere but
        # on a fresh one. Comparing the installed package.json against the pin keeps
        # `bun add` off the hot path while still following the pin. A read failure
        # yields an empty value, which never compares equal, so an unreadable or
        # half-written tree reinstalls rather than running at an unknown version.
        #
        # The tree is dropped rather than updated in place, so packages that
        # upstream renamed cannot linger from the previous release (as
        # dsh-client-ui-settings did when it became dsh-client-ui-settings-general),
        # and an install interrupted part-way is rebuilt from scratch next run
        # rather than being trusted.
        #
        # It is dropped when the PATCH SET changed too, not only when the harness
        # version changed. A patch is a diff against the pristine bundle, so it
        # cannot be applied to a tree that already carries an earlier patch: the
        # bytes it matches are gone. The patch set's identity is recorded in the
        # tree, and a tree whose identity differs is reinstalled from the pinned
        # tarball -- offline, from the store and the bun cache -- so the patch set
        # is always applied to the pristine bundle. A tree installed by an older
        # wrapper carries no identity, so it reinstalls once and then settles.
        dsh_pkg="$dsh_install/node_modules/@deepseek-ai/dsh/package.json"
        dsh_installed=""
        if [ -f "$dsh_pkg" ]; then
          dsh_installed=$(bun -e 'process.stdout.write(require(process.argv[1]).version)' "$dsh_pkg" 2>/dev/null || true)
        fi
        dsh_patch_id_file="$dsh_install/.patch-set-id"
        dsh_patch_id_installed=""
        if [ -f "$dsh_patch_id_file" ]; then
          dsh_patch_id_installed=$(cat "$dsh_patch_id_file")
        fi
        if [ "$dsh_installed" != "${dsh-version}" ] || [ "$dsh_patch_id_installed" != "${patch-set-id}" ]; then
          rm -rf "$dsh_install"
          mkdir -p "$dsh_install"
          # Installed from the hash-pinned tarball rather than from the registry
          # spec: the bytes unpacked here are the ones nix verified at build
          # time. The tarball is copied into the install root first and
          # referenced RELATIVELY, so the recorded dependency stays inside the
          # install root and node_modules/@deepseek-ai/dsh is a real directory --
          # not a symlink into the read-only nix store, which the patches below
          # could not write into.
          cp "${dsh-tarball}" "$dsh_install/${dsh-tarball-name}"
          (cd "$dsh_install" && bun add --silent "./${dsh-tarball-name}") >/dev/null
          printf '%s' "${patch-set-id}" > "$dsh_install/.patch-set-id"
        fi

        # The patch engine.
        #
        # It knows HOW to apply a step and nothing about WHICH steps exist: the
        # list of calls below is interpolated from patches/ by the nix expression
        # above. A step names a PACKAGE-relative target ("dsh-llm/lib/index.js"),
        # which is resolved against the install tree -- the tree this wrapper
        # installs, patches and execs.
        #
        # Only the install tree is patched, not the bun cache. The cache is what a
        # future `bun add` copies FROM, and it keeps every version ever installed
        # under a directory name that does not carry the version the package.json
        # declares, so a diff written for the installed release cannot be matched
        # against the stale ones -- they would report a mismatch on every launch.
        # The install tree is repatched after every install, so it is the only
        # tree that has to be patched.
        #
        # The dry run before the real application is what keeps a mismatched
        # patch out of the file: a hunk that no longer matches leaves the target
        # untouched and is reported instead of half-applied.
        patch_report() {
          echo "dsh: $1" >&2
        }

        # Every expect of a step must be present for the step to count as
        # applied. That is what makes the patch set idempotent: a file that
        # already carries the patched text is left alone, so the wrapper can run
        # the patch set on every launch without re-patching anything.
        patch_has_expects() {
          local file=$1
          shift
          local expect
          for expect in "$@"; do
            grep -qF "$expect" "$file" || return 1
          done
          return 0
        }

        # A unified diff, applied with the `patch` tool. The diff's paths are
        # relative to the package it targets, so the patch tool is pointed at the
        # package root and the diff names the file inside it.
        apply_diff() {
          local name=$1 target=$2 diff=$3
          shift 3
          local pkg="''${target%%/*}"
          local rel="''${target#*/}"
          local base="$dsh_install/node_modules/@deepseek-ai/$pkg"
          local file="$base/$rel"
          if [ ! -f "$file" ]; then
            patch_report "patch '$name' has no target '$target' in the install tree"
            return 0
          fi
          if patch_has_expects "$file" "$@"; then
            return 0
          fi
          if ! patch --batch --forward --no-backup-if-mismatch -p1 -d "$base" --dry-run < "$diff" >/dev/null 2>&1; then
            patch_report "patch '$name' does not apply to $target; upstream changed it, nothing patched"
            return 0
          fi
          if ! patch --batch --forward --no-backup-if-mismatch -p1 -d "$base" < "$diff" >/dev/null 2>&1; then
            patch_report "patch '$name' failed to apply to $target"
            return 0
          fi
          if ! patch_has_expects "$file" "$@"; then
            patch_report "patch '$name' did not take effect in $target"
          fi
        }

        # A pattern and its replacement, for the minified browser bundles where a
        # unified diff would be a file of noise no reviewer can read.
        #
        # The fifth argument says how many sites the pattern replaces: `single`
        # replaces the first one, `global` replaces every one. The minified
        # bundle is ONE enormous line, so a pattern that upstream writes twice
        # -- two guards, two copies of the same predicate -- is two sites on one
        # line, and a single-site replacement would only reach the first.
        apply_replace() {
          local name=$1 target=$2 needle=$3 replacement=$4 mode=$5
          shift 5
          local pkg="''${target%%/*}"
          local rel="''${target#*/}"
          local file="$dsh_install/node_modules/@deepseek-ai/$pkg/$rel"
          local flag=""
          if [ "$mode" = "global" ]; then
            flag="g"
          fi
          if [ ! -f "$file" ]; then
            patch_report "patch '$name' has no target '$target' in the install tree"
            return 0
          fi
          if patch_has_expects "$file" "$@"; then
            return 0
          fi
          if ! grep -qE "$needle" "$file"; then
            patch_report "patch '$name' found no match in $target; upstream changed it, nothing patched"
            return 0
          fi
          sed -i -E "s|$needle|$replacement|$flag" "$file"
          if ! patch_has_expects "$file" "$@"; then
            patch_report "patch '$name' did not take effect in $target"
          fi
        }

        # The post-condition of a patch: the listed strings must be GONE from the
        # tree once the patches have run. A leftover is a copy the patch set does
        # not know about -- a vendored copy of a module in a later release -- and
        # is reported rather than missed.
        apply_verify() {
          local name=$1
          shift
          local needle found
          for needle in "$@"; do
            # `|| true`: grep exits 1 when it finds nothing, which is the GOOD
            # case here, and the wrapper runs with `set -e`.
            found=$(grep -RlF --include='*.js' --include='*.cjs' -- "$needle" \
              "$dsh_install/node_modules/@deepseek-ai" 2>/dev/null | head -3 || true)
            if [ -n "$found" ]; then
              patch_report "patch '$name' left upstream's default in place in: $(echo "$found" | tr '\n' ' ')"
            fi
          done
        }

    ${step-calls}
        exec "$dsh_install/node_modules/.bin/dsh" "$@"
  '';
}
