# Prices a prompt at a FIXED four characters per token
# (`@deepseek-ai/dsh-token-meter`: `CHARS_PER_TOKEN = 4`), which is a
# heuristic for prose and a serious under-count for code: on 272 KB of
# harness source the Copilot endpoint counted 104316 input tokens where the
# meter says 68056 -- 2.61 characters per token, a factor of 1.53.
#
# The meter's number is what dsh compacts on, and dsh compacts at 0.8 of the
# model's declared context window, so with the stock density a session is
# allowed to reach 1.22 times the model's real limit before dsh compacts --
# and the endpoint then rejects the request with "prompt is too long: N
# tokens > M maximum". dsh cannot recover from that on its own: its overflow
# retry keys off the usage of a response, and a rejected request has no usage
# to read.
#
# 2.6 is the measured density of code, so the meter becomes accurate for code
# and dsh's own 0.8 threshold lands where it was designed to: 80 % of the
# window. The trade is that prose is over-counted by about half again, so a
# prose-heavy session compacts early. That is the safe direction --
# over-counting costs context, under-counting costs the session.
#
# The estimator ships TWICE -- once in the package entry point and once under
# `lib/types/`, which is what the `./estimate` subpath export resolves to,
# and what the harness imports. Patching only the entry point left the copy
# that actually runs at the stock density, so every copy carrying the
# constant is rewritten.
{
  name = "token-meter";
  summary = "2.6 characters per token instead of the stock 4";
  steps = [
    {
      kind = "diff";
      target = "dsh-token-meter/lib/index.js";
      diff = ''
        --- a/lib/index.js
        +++ b/lib/index.js
        @@ -13,7 +13,7 @@
         * @module @deepseek-ai/dsh-token-meter/estimate
         */
         /** Fixed text-density estimate used until exact tokenization is needed. */
        -const CHARS_PER_TOKEN = 4;
        +const CHARS_PER_TOKEN = 2.6;
         /** Per-block structural overhead for JSON framing and type tags. */
         const BLOCK_OVERHEAD = 4;
         /**
      '';
      expect = [
        "const CHARS_PER_TOKEN = 2.6;"
      ];
    }
    {
      kind = "diff";
      target = "dsh-token-meter/lib/types/estimate.js";
      diff = ''
        --- a/lib/types/estimate.js
        +++ b/lib/types/estimate.js
        @@ -6,7 +6,7 @@
          * @module @deepseek-ai/dsh-token-meter/estimate
          */
         /** Fixed text-density estimate used until exact tokenization is needed. */
        -const CHARS_PER_TOKEN = 4;
        +const CHARS_PER_TOKEN = 2.6;
         /** Per-block structural overhead for JSON framing and type tags. */
         const BLOCK_OVERHEAD = 4;
         /** Role-field framing overhead added to every priced message. */
      '';
      expect = [
        "const CHARS_PER_TOKEN = 2.6;"
      ];
    }
    {
      kind = "replace";
      target = "dsh-repeat-tool-reminder/lib/index.js";
      needle = "const CHARS_PER_TOKEN = 4;";
      replacement = "const CHARS_PER_TOKEN = 2.6;";
      expect = [
        "const CHARS_PER_TOKEN = 2.6;"
      ];
    }
    {
      kind = "replace";
      target = "dsh-session-persistence-jsonl/lib/worker.cjs";
      needle = "const CHARS_PER_TOKEN = 4;";
      replacement = "const CHARS_PER_TOKEN = 2.6;";
      expect = [
        "const CHARS_PER_TOKEN = 2.6;"
      ];
    }
    {
      kind = "replace";
      target = "dsh-llm/lib/types/output-cap.js";
      needle = "const CHARS_PER_TOKEN = 4;";
      replacement = "const CHARS_PER_TOKEN = 2.6;";
      expect = [
        "const CHARS_PER_TOKEN = 2.6;"
      ];
    }
    {
      kind = "replace";
      target = "dsh-llm/lib/index.js";
      needle = "const CHARS_PER_TOKEN = 4;";
      replacement = "const CHARS_PER_TOKEN = 2.6;";
      expect = [
        "const CHARS_PER_TOKEN = 2.6;"
      ];
    }
    {
      kind = "replace";
      target = "dsh-tmux-context/lib/index.js";
      needle = "const CHARS_PER_TOKEN = 4;";
      replacement = "const CHARS_PER_TOKEN = 2.6;";
      expect = [
        "const CHARS_PER_TOKEN = 2.6;"
      ];
    }
    {
      kind = "replace";
      target = "dsh-session-persistence-sqlite/lib/worker.cjs";
      needle = "const CHARS_PER_TOKEN = 4;";
      replacement = "const CHARS_PER_TOKEN = 2.6;";
      expect = [
        "const CHARS_PER_TOKEN = 2.6;"
      ];
    }
    {
      kind = "verify";
      absent = [ "const CHARS_PER_TOKEN = 4;" ];
    }
  ];
}
