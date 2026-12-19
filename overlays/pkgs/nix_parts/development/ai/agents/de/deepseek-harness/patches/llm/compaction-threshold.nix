# The compaction threshold lands at NINETY PER CENT of the context window.
#
# Upstream's default is 80 %: `resolveCompactSpec` computes
#
#   messageBudgetTokens = contextWindow - reservedCompletionTokens
#   pressureBudgetTokens = messageBudgetTokens - headroomTokens
#   thresholdTokens      = floor(min(contextWindow * thresholdRatio, pressureBudgetTokens))
#
# with `DEFAULT_THRESHOLD_RATIO = .8` and a default headroom of 65536 tokens.
#
# The headroom is what stops the ratio from being reachable. The threshold is
# the MINIMUM of the ratio and the pressure budget, so on the route this
# deployment actually drives -- `halogen-swift15-abliterated-572k`, a 572160
# window with a 16384-token output reserve -- the ratio alone would give
# 514944 (90 %), but the pressure budget with the stock 64K headroom gives
# 490240, and the smaller of the two wins. Raising the ratio alone would
# have moved the trigger from 80 % to 85.7 % and stopped there. The headroom
# has to shrink for the ratio to mean anything, so it goes to 32768 --
# which is also the summarizer's own output cap, since the compaction
# engine derives `maxTokens` from the headroom, and a summary of a
# 572160-token conversation in 32K tokens is ample.
#
# With both, the trigger is floor(min(572160 * 0.9, 572160 - 16384 - 32768))
# = floor(min(514944, 523008)) = 514944, which is 90.0 % of the window, and
# the 8064 tokens of slack that remain between the trigger and the pressure
# budget are left for the request's own completion.
#
# The per-route reserves are not changed here, so a route whose output
# reserve is a large share of its window still cannot reach 90 %: the
# pressure budget caps it. The 262144-window routes reserve 32768, so their
# ceiling is 87.5 %, and the 1048576-window routes reserve 131072, so theirs
# is 84.4 %. Those reserves are the request's real output cap and are
# charged to the same window as the prompt; lowering them would raise the
# ceiling at the cost of the model's own answer length, which is the
# operator's call and not this patch's.
#
# The threshold is only as good as the number compared against it, which is
# why the companion patch (llm/token-meter-anchor) makes the meter's
# baseline the provider's own count. With the meter over-ruling the
# provider by a factor of 1.398 on this workload, the threshold this patch
# sets was being crossed at 57 % of the window.
{
  name = "compaction-threshold";
  summary = "compaction at 90% of the context window instead of 80%";
  steps = [
    {
      kind = "diff";
      target = "dsh-compaction-basic/lib/index.js";
      diff = ''
        --- a/lib/index.js
        +++ b/lib/index.js
        @@ -43,7 +43,7 @@
         * @module @deepseek-ai/dsh-compaction-basic/config
         */
         /** Default request-pressure fraction for every routed model. */
        -const DEFAULT_THRESHOLD_RATIO = .8;
        +const DEFAULT_THRESHOLD_RATIO = .9;
         /** Default verbatim-tail fraction for every routed model. */
         const DEFAULT_RETAIN_RATIO = .16;
         /** Fields shared by top-level defaults and exact-target overrides. */
        @@ -91,7 +91,7 @@
        	validateKeys(config, BASIC_COMPACT_CONFIG_KEYS, "BasicCompactionConfig");
        	validatePolicy(config, "BasicCompactionConfig");
        	if (config.auto !== void 0 && typeof config.auto !== "boolean") throw new Error("BasicCompactionConfig: auto must be a boolean");
        -	const headroomTokens = config.headroomTokens ?? 65536;
        +	const headroomTokens = config.headroomTokens ?? 32768;
        	const maxTokens = config.maxTokens ?? headroomTokens;
        	assertPositiveInteger("BasicCompactionConfig.maxTokens (explicit or from headroomTokens)", maxTokens);
        	const thresholdRatio = config.thresholdRatio ?? DEFAULT_THRESHOLD_RATIO;
      '';
      expect = [
        "const DEFAULT_THRESHOLD_RATIO = .9;"
        "const headroomTokens = config.headroomTokens ?? 32768;"
      ];
    }
    {
      kind = "verify";
      absent = [
        "const DEFAULT_THRESHOLD_RATIO = .8;"
        "const headroomTokens = config.headroomTokens ?? 65536;"
      ];
    }
  ];
}
