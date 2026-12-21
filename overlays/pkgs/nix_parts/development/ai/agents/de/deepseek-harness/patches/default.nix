# The patch set applied to the harness when the wrapper starts it.
#
# One folder per category, one file per patch: a patch is added by dropping a
# file into its category folder, and the categories are flattened here into
# the single ordered list the wrapper applies. The order is the category name
# order -- browser, context, host, llm -- and is stable across releases.
#
# A patch is a name, a summary and a list of steps:
#
#   kind = "diff"     a unified diff, applied with the `patch` tool. The
#                     diff's paths are relative to the PACKAGE it targets,
#                     so one diff applies to every copy of that package.
#   kind = "replace"  an extended regular expression and its replacement,
#                     for the minified browser bundles. A replace step may
#                     carry `global = true`, which replaces EVERY site the
#                     pattern matches instead of only the first: the
#                     minified bundle is one enormous line, so two sites
#                     upstream writes are two sites on that line.
#   kind = "verify"   a post-condition on the whole tree: the strings listed
#                     must be gone once the patches have run.
#
# Every step names its target as a package-relative path
# ("dsh-llm/lib/index.js") and lists the text that must be present in the
# patched file. That list is what makes the patch idempotent: a file that
# already carries it is left alone, so the wrapper can run the patch set on
# every launch.
let
  categories = {
    browser = import ./browser;
    context = import ./context;
    fs = import ./fs;
    host = import ./host;
    llm = import ./llm;
    profile = import ./profile;
  };

  # Every patch carries the name of its file; the category is prefixed here,
  # so a patch is named by where it lives ("llm/retry-policy").
  flatten =
    category: patches:
    map (patch: patch // { name = "${category}/${patch.name}"; }) (builtins.attrValues patches);
in
builtins.concatLists (
  map (category: flatten category categories.${category}) (builtins.attrNames categories)
)
