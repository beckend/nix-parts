# The compaction threshold lands at NINETY PER CENT of the context window.
#
# Through 0.4.0 upstream's default was 80 %: `resolveCompactSpec` computes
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
# has to shrink for the ratio to mean anything, so it goes to 32768.
#
# With both, the trigger is floor(min(572160 * 0.9, 572160 - 16384 - 32768))
# = floor(min(514944, 523008)) = 514944, which is 90.0 % of the window, and
# the 8064 tokens of slack that remain between the trigger and the pressure
# budget are left for the request's own completion.
#
# 0.4.1-alpha.1 ADOPTED the house values: `DEFAULT_THRESHOLD_RATIO = .9` and
# `DEFAULT_HEADROOM_TOKENS = 32768` are upstream's own defaults now, so the
# diff this patch once carried degenerated -- its context lines were the old
# bytes -- and is gone. Two things remain.
#
# The summary output cap. Upstream derived maxTokens from the headroom
# (`config.maxTokens ?? headroomTokens`), so the 32K headroom capped
# summaries at 32K too. 0.4.1-alpha.1 decoupled the two
# (`config.maxTokens ?? config.headroomTokens ?? DEFAULT_SUMMARY_TOKENS`)
# and gave the cap its own default of 65536 -- double what the house ran.
# This patch pins `DEFAULT_SUMMARY_TOKENS` back to 32768: the compaction
# engine's summary of a 572160-token conversation in 32K tokens is ample,
# and the cap is the summarizer's own request, charged to the summary
# model's window -- not to the conversation's.
#
# The presence guard. The expect list asserts the house values ARE upstream's
# defaults (.9, headroom 32768, summary cap 32768), so a later release that
# moves any of them is reported loudly instead of silently re-costing
# compaction; the closing verify keeps the pre-0.4.1 bytes out of the tree.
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
  summary = "compaction at 90% of the context window; the summary cap stays 32K";
  steps = [
    {
      kind = "replace";
      target = "dsh-compaction-basic/lib/index.js";
      needle = "const DEFAULT_SUMMARY_TOKENS = 65536;";
      replacement = "const DEFAULT_SUMMARY_TOKENS = 32768;";
      expect = [
        "const DEFAULT_THRESHOLD_RATIO = .9;"
        "const DEFAULT_HEADROOM_TOKENS = 32768;"
        "const DEFAULT_SUMMARY_TOKENS = 32768;"
      ];
    }
    {
      kind = "verify";
      absent = [
        "const DEFAULT_THRESHOLD_RATIO = .8;"
        "const headroomTokens = config.headroomTokens ?? 65536;"
        "const DEFAULT_SUMMARY_TOKENS = 65536;"
      ];
    }
  ];
}
