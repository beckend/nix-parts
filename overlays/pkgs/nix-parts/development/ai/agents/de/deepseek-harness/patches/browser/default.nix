# The browser bundles: the client-side code the web UI ships.
#
# Every patch in this folder targets a MINIFIED bundle, where a site sits
# inside one enormous line. A unified diff of such a site is a file of noise
# no reviewer can read, and it breaks on the next re-minification upstream,
# so these patches carry a PATTERN (an extended regular expression) instead
# of a diff. The node-side patches, in ../host and ../llm, are line-oriented
# and are carried as diffs applied with the `patch` tool.
{
  settings-persistence = import ./settings-persistence.nix;
  subagent-catalog-order = import ./subagent-catalog-order.nix;
  subagent-model-selection = import ./subagent-model-selection.nix;
}
