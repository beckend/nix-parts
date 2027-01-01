# The host process: the CLI that starts the harness and the web server it
# serves.
#
# These bundles are node-side and line-oriented, so their patches are
# unified diffs applied with the `patch` tool.
{
  command-compact-background = import ./command-compact-background.nix;
  subagent-model-notice = import ./subagent-model-notice.nix;
  subagent-model-selection = import ./subagent-model-selection.nix;
  terminal-protocol-replies = import ./terminal-protocol-replies.nix;
  wildcard-bind = import ./wildcard-bind.nix;
}
