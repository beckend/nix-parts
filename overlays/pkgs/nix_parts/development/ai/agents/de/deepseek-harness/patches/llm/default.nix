# The model API layer: the requests that reach the provider.
#
# These bundles are node-side and line-oriented, so their patches are
# unified diffs applied with the `patch` tool.
{
  compaction-threshold = import ./compaction-threshold.nix;
  current-model-selection = import ./current-model-selection.nix;
  default-thinking-max = import ./default-thinking-max.nix;
  interrupted-continuation = import ./interrupted-continuation.nix;
  retry-follows-model = import ./retry-follows-model.nix;
  retry-policy = import ./retry-policy.nix;
  stream-idle-timeout = import ./stream-idle-timeout.nix;
  token-meter = import ./token-meter.nix;
  temperature = import ./temperature.nix;
  temperature-deepseek = import ./temperature-deepseek.nix;
  token-meter-anchor = import ./token-meter-anchor.nix;
  tool-failure-informs = import ./tool-failure-informs.nix;
  turn-failure-continues = import ./turn-failure-continues.nix;
}
