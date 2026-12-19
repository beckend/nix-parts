# A failed model request is retried far more patiently than upstream ships.
#
# Upstream's retry policy is provider-owned and its DEFAULTS are five
# retries with a 500ms initial delay and a TEN SECOND cap on the exponential
# backoff (dsh-llm/lib/types/retry-policy.js: DEFAULT_MAX_RETRIES,
# DEFAULT_INITIAL_DELAY_MS, DEFAULT_MAX_DELAY_MS). A provider route that does
# not spell out its own `retryPolicy` inherits those defaults through
# resolveRetryPolicy, and the executor -- the dsh-llm-retry plugin, which
# dsh-base registers for every profile -- runs the resolved policy on the
# agent's request-error hook. So those constants are the policy in force for
# every provider here.
#
# Five retries inside a ten-second cap is a policy for a blip: a provider that
# is rate limiting for a minute, or a gateway that is down for two, is given
# up on long before it recovers, and the turn dies carrying the provider's
# error.
#
# This raises the defaults to HUNDRED retries with the backoff capped at FIVE
# MINUTES (300000ms). The SHAPE of the curve is untouched -- the executor
# already computes `min(initialDelayMs * 2 ** (retry - 1), maxDelayMs)` with
# 10% jitter (dsh-llm-retry's localDelay) -- so only the retry count and the
# cap change. The delay sequence becomes 0.5s, 1s, 2s, 4s ... 256s, and 300s
# for every retry from the eleventh on.
#
# The price of the patience is the wall clock: a provider that stays down
# holds the turn for the whole schedule -- roughly 108 minutes of backoff
# before the thirty-first attempt gives up, and about five and a half hours
# before the hundredth. That is the trade made deliberately here -- a session
# that waits out an outage resumes where it was, and a session that gives up
# does not.
#
# The wider cap also widens what counts as a waitable answer to the provider.
# A rate limit that asks for longer than the cap (a Retry-After above five
# minutes) still ends the recovery in normal mode: the executor gives up
# rather than wait longer than maxDelayMs.
#
# The policy module ships in six copies: the bundled entry point and the
# per-module tree of dsh-llm, and a vendored copy of the whole library in
# dsh-tmux-context, dsh-repeat-tool-reminder, dsh-session-persistence-jsonl
# and dsh-session-persistence-sqlite (whose worker bundles carry the module
# too). Every copy is listed below, because a diff names one file. The
# closing step checks that no copy was left at the upstream default, so a
# copy that appears in a later release is reported rather than silently
# missed.
{
  name = "retry-policy";
  summary = "100 retries, exponential backoff capped at five minutes";
  steps = [
    {
      kind = "diff";
      target = "dsh-llm/lib/index.js";
      diff = ''
        --- a/lib/index.js
        +++ b/lib/index.js
        @@ -348,9 +348,9 @@
         *
         * @module @deepseek-ai/dsh-llm/retry-policy
         */
        -const DEFAULT_MAX_RETRIES = 5;
        +const DEFAULT_MAX_RETRIES = 100;
         const DEFAULT_INITIAL_DELAY_MS = 500;
        -const DEFAULT_MAX_DELAY_MS = 1e4;
        +const DEFAULT_MAX_DELAY_MS = 300_000;
         const DEFAULT_JITTER_RATIO = .1;
         const DEFAULT_RETRYABLE_CODES = Object.freeze([
         	EMPTY_RESPONSE_CODE,
      '';
      expect = [
        "const DEFAULT_MAX_RETRIES = 100;"
        "const DEFAULT_MAX_DELAY_MS = 300_000;"
      ];
    }
    {
      kind = "diff";
      target = "dsh-llm/lib/types/retry-policy.js";
      diff = ''
        --- a/lib/types/retry-policy.js
        +++ b/lib/types/retry-policy.js
        @@ -9,9 +9,9 @@
         import z from '@deepseek-ai/schemastery';
         import { MAX_TIMER_DELAY_MS } from '@deepseek-ai/dsh-timeout';
         import { EMPTY_RESPONSE_CODE, RETRY_CODE_CHOICES } from "./error.js";
        -const DEFAULT_MAX_RETRIES = 5;
        +const DEFAULT_MAX_RETRIES = 100;
         const DEFAULT_INITIAL_DELAY_MS = 500;
        -const DEFAULT_MAX_DELAY_MS = 10_000;
        +const DEFAULT_MAX_DELAY_MS = 300_000;
         const DEFAULT_JITTER_RATIO = 0.1;
         const DEFAULT_RETRYABLE_CODES = Object.freeze([
             EMPTY_RESPONSE_CODE,
      '';
      expect = [
        "const DEFAULT_MAX_RETRIES = 100;"
        "const DEFAULT_MAX_DELAY_MS = 300_000;"
      ];
    }
    {
      kind = "diff";
      target = "dsh-tmux-context/lib/index.js";
      diff = ''
        --- a/lib/index.js
        +++ b/lib/index.js
        @@ -1039,9 +1039,9 @@
         *
         * @module @deepseek-ai/dsh-llm/retry-policy
         */
        -const DEFAULT_MAX_RETRIES = 5;
        +const DEFAULT_MAX_RETRIES = 100;
         const DEFAULT_INITIAL_DELAY_MS = 500;
        -const DEFAULT_MAX_DELAY_MS = 1e4;
        +const DEFAULT_MAX_DELAY_MS = 300_000;
         const DEFAULT_JITTER_RATIO = .1;
         const DEFAULT_RETRYABLE_CODES = Object.freeze([
         	EMPTY_RESPONSE_CODE,
      '';
      expect = [
        "const DEFAULT_MAX_RETRIES = 100;"
        "const DEFAULT_MAX_DELAY_MS = 300_000;"
      ];
    }
    {
      kind = "diff";
      target = "dsh-repeat-tool-reminder/lib/index.js";
      diff = ''
        --- a/lib/index.js
        +++ b/lib/index.js
        @@ -1038,9 +1038,9 @@
         *
         * @module @deepseek-ai/dsh-llm/retry-policy
         */
        -const DEFAULT_MAX_RETRIES = 5;
        +const DEFAULT_MAX_RETRIES = 100;
         const DEFAULT_INITIAL_DELAY_MS = 500;
        -const DEFAULT_MAX_DELAY_MS = 1e4;
        +const DEFAULT_MAX_DELAY_MS = 300_000;
         const DEFAULT_JITTER_RATIO = .1;
         const DEFAULT_RETRYABLE_CODES = Object.freeze([
         	EMPTY_RESPONSE_CODE,
      '';
      expect = [
        "const DEFAULT_MAX_RETRIES = 100;"
        "const DEFAULT_MAX_DELAY_MS = 300_000;"
      ];
    }
    {
      kind = "diff";
      target = "dsh-session-persistence-jsonl/lib/worker.cjs";
      diff = ''
        --- a/lib/worker.cjs
        +++ b/lib/worker.cjs
        @@ -4726,9 +4726,9 @@
         *
         * @module @deepseek-ai/dsh-llm/retry-policy
         */
        -const DEFAULT_MAX_RETRIES = 5;
        +const DEFAULT_MAX_RETRIES = 100;
         const DEFAULT_INITIAL_DELAY_MS = 500;
        -const DEFAULT_MAX_DELAY_MS = 1e4;
        +const DEFAULT_MAX_DELAY_MS = 300_000;
         const DEFAULT_JITTER_RATIO = .1;
         const DEFAULT_RETRYABLE_CODES = Object.freeze([
         	EMPTY_RESPONSE_CODE,
      '';
      expect = [
        "const DEFAULT_MAX_RETRIES = 100;"
        "const DEFAULT_MAX_DELAY_MS = 300_000;"
      ];
    }
    {
      kind = "diff";
      target = "dsh-session-persistence-sqlite/lib/worker.cjs";
      diff = ''
        --- a/lib/worker.cjs
        +++ b/lib/worker.cjs
        @@ -3878,9 +3878,9 @@
         *
         * @module @deepseek-ai/dsh-llm/retry-policy
         */
        -const DEFAULT_MAX_RETRIES = 5;
        +const DEFAULT_MAX_RETRIES = 100;
         const DEFAULT_INITIAL_DELAY_MS = 500;
        -const DEFAULT_MAX_DELAY_MS = 1e4;
        +const DEFAULT_MAX_DELAY_MS = 300_000;
         const DEFAULT_JITTER_RATIO = .1;
         const DEFAULT_RETRYABLE_CODES = Object.freeze([
         	EMPTY_RESPONSE_CODE,
      '';
      expect = [
        "const DEFAULT_MAX_RETRIES = 100;"
        "const DEFAULT_MAX_DELAY_MS = 300_000;"
      ];
    }
    {
      kind = "verify";
      absent = [ "const DEFAULT_MAX_RETRIES = 5;" ];
    }
  ];
}
