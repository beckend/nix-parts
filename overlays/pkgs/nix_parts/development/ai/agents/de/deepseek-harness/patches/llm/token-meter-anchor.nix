# The meter's baseline is the PROVIDER's own count, not the larger of the two.
#
# `measure()` prices a request two ways and picks a baseline between them: the
# provider's reported `usage` for the anchor request, and the meter's own
# heuristic estimate of that same request (the tool schemas plus the surface
# the anchor saw). Upstream takes the LARGER of the two:
#
#   baseline = usage !== null && usageTokens(usage) >= estimatedAnchorTokens
#       ? { kind: "usage", ... } : { kind: "estimated", ... }
#
# That rule is a density constant in disguise. The estimate is priced at a
# fixed CHARS_PER_TOKEN, so it is the larger number on every route whose
# tokenizer is denser than that constant -- and the provider, which is the
# authority on its own window, is then overruled by a heuristic calibrated on
# some other route's content.
#
# It bit this deployment. On `linken-strix-halo-1/halogen-swift15-abliterated-572k`
# (contextWindow 572160) a session reached a provider prompt of 327044 tokens
# and the harness compacted there -- the context meter reading 330K of 572K,
# 57 % of the window. The trigger was not that number: the measured
# `totalTokens` was 459606 against a threshold of 457728, because the estimate
# of the same request was 459290 (the tool schemas alone estimate to 81292
# against the provider's own prompt count) and the estimate won the
# comparison by a factor of 1.398. The measured density of that session's
# content was 3.60 characters per token across 550 usage samples, against
# the 2.6 the meter assumes.
#
# So the provider's count is used whenever the provider has reported one, and
# the estimate overrules it ONLY when the estimate claims more than TWICE the
# provider's count. No tokenizer differs by a factor of two, so a 2x gap is
# not a density difference: it is a provider reporting a different number
# than the request it answered -- a server that counts only the uncached
# part of the prompt and never reports the cached remainder, say -- and for
# that case the estimate IS the safer basis. The factor is the price of
# keeping that guard, and it is the one thing here that is a judgement call
# rather than a measurement.
#
# The effect on the trigger is that `totalTokens` becomes the provider's
# count plus the surface's movement since that count -- which is what the
# context meter in the UI already shows the operator -- so the compaction
# threshold is finally compared against the number the operator can see.
#
# The density constant is NOT touched here: it still governs the movement
# since the anchor and the estimate of a request the provider has not
# answered yet, and an over-estimate is the safe direction for both.
{
  name = "token-meter-anchor";
  summary = "the provider's own count is the meter's baseline; the estimate overrules it only above a factor of two";
  steps = [
    {
      kind = "diff";
      target = "dsh-token-meter/lib/index.js";
      diff = ''
        --- a/lib/index.js
        +++ b/lib/index.js
        @@ -860,7 +860,7 @@
        			const anchorSurfaceTokens = priceSurface(state.anchorNodes, pricing, fileText).surfaceTokens + anchor.assistantTokens;
        			const estimatedAnchorTokens = estimateToolsTokens(header) + anchorSurfaceTokens;
        			const usage = anchor.usage;
        -			baseline = usage !== null && usageTokens(usage) >= estimatedAnchorTokens ? {
        +			baseline = usage !== null && usageTokens(usage) * 2 >= estimatedAnchorTokens ? {
        				kind: "usage",
        				tokens: usageTokens(usage),
        				usage
      '';
      expect = [
        "baseline = usage !== null && usageTokens(usage) * 2 >= estimatedAnchorTokens ? {"
      ];
    }
    {
      kind = "verify";
      absent = [ "usageTokens(usage) >= estimatedAnchorTokens ?" ];
    }
  ];
}
