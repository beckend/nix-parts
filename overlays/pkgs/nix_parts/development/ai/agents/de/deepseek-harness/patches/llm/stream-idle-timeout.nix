# The provider stream idle timeout is raised from five minutes to one hour.
#
# Every adapter stream read is watched by an idle watchdog
# (`@deepseek-ai/dsh-timeout`'s `idleWatchdog`): while a read is outstanding,
# a stream that has produced nothing for `streamIdleTimeoutMs` aborts the
# request. The window is per READ, not per request -- the watchdog is armed
# again for the next chunk -- so a stream that keeps trickling never trips it,
# however long the turn runs. Only a SILENT stream is ever at risk.
#
# Upstream's default is five minutes, and it is written twice in each provider
# bundle: once as the constant (`DEFAULT_STREAM_IDLE_TIMEOUT_MS = 3e5`, the
# schemastery default of the `streamIdleTimeoutMs` field) and once as the
# literal fallback in the provider resolver (`source.streamIdleTimeoutMs ?? 3e5`
# in dsh-llm-pi-ai, `config.streamIdleTimeoutMs ?? 3e5` in dsh-llm-deepseek).
# A route that does not spell out `streamIdleTimeoutMs` inherits the fallback,
# and that fallback is the number the adapter watches with, so BOTH spellings
# are rewritten -- patching only the constant would leave the value in force
# exactly where it is used.
#
# Five minutes is short for the routes this harness drives. A reasoning model
# behind a coding-plan gateway can think for a long time before the first
# token arrives, and the gateway can hold a request behind its own traffic; in
# both cases the socket is open and healthy but has nothing to say. The
# window closing on such a stream ends the turn with
#
#   Failure reason: pi-ai stream idle timeout after 300000ms
#
# The TIMEOUT it raises is one of the retryable codes (dsh-llm's
# DEFAULT_RETRYABLE_CODES lists TIMEOUT), so the retry policy
# (llm/retry-policy) takes the request again -- but only after the window has
# already closed, which is the wrong way round: the quietness is exactly what
# the window punished, and the retry the quietness warranted had to wait for
# the punishment to land first.
#
# One hour is the new window. The number is written out in full (`3600000`)
# rather than in the scientific notation the bundle uses for the stock value,
# because it is a duration someone has to hold against a wall clock, not a
# magnitude.
#
# The price is the wall clock on a genuinely dead connection: the harness now
# waits an hour before it admits that a socket will never answer, where it
# used to wait five minutes. Nothing else waits on that clock -- the
# harness's own cancellation still ends the read at once, because the
# watchdog fuses the caller's signal -- and the retry policy runs after the
# window closes, so a provider that is down is recovered from rather than
# merely detected.
#
# Both providers that carry the default are patched: dsh-llm-pi-ai, where the
# failure came from, and dsh-llm-deepseek, which has the same constant and
# the same fallback. dsh-llm-pi-ai ships the module TWICE -- the package
# entry point and a per-module tree under `lib/provider-row.js` -- and both
# carry the constant, so both are rewritten. The `lib/types/*.d.ts`
# declarations beside them carry the same number as a type-level literal and
# are never read at runtime, so they are left alone -- the line the
# llm/retry-policy patch draws for the policy it changes.
{
  name = "stream-idle-timeout";
  summary = "one hour of stream idle instead of the stock five minutes";
  steps = [
    {
      kind = "diff";
      target = "dsh-llm-pi-ai/lib/index.js";
      diff = ''
        --- a/lib/index.js
        +++ b/lib/index.js
        @@ -951,7 +951,7 @@
         //#endregion
         //#region lib/types/config.js
         /** Default maximum idle interval while an adapter stream read is outstanding. */
        -const DEFAULT_STREAM_IDLE_TIMEOUT_MS = 3e5;
        +const DEFAULT_STREAM_IDLE_TIMEOUT_MS = 3600000;
         /**
         * Default cap on aggregate base64 image payload, excluding text, tools, and
         * JSON overhead. Retained image count depends on actual encoded sizes;
        @@ -1136,7 +1136,7 @@
         		if (source.baseURL !== void 0 && source.baseURL.length === 0) throw new Error(`llm-pi-ai: provider "''${provider}" has an empty baseURL`);
         		if (source.displayName !== void 0 && source.displayName.length === 0) throw new Error(`llm-pi-ai: provider "''${provider}" has an empty displayName`);
         		assertValidHeaders(provider, source.headers);
        -		const streamIdleTimeoutMs = source.streamIdleTimeoutMs ?? 3e5;
        +		const streamIdleTimeoutMs = source.streamIdleTimeoutMs ?? 3600000;
         		if (!Number.isFinite(streamIdleTimeoutMs) || streamIdleTimeoutMs <= 0 || streamIdleTimeoutMs > MAX_TIMER_DELAY_MS) throw new Error(`llm-pi-ai: provider "''${provider}" streamIdleTimeoutMs must be a positive finite number no greater than ''${MAX_TIMER_DELAY_MS}`);
         		const maxRequestImageBytes = source.maxRequestImageBytes ?? 20971520;
         		if (!Number.isSafeInteger(maxRequestImageBytes) || maxRequestImageBytes <= 0) throw new Error(`llm-pi-ai: provider "''${provider}" maxRequestImageBytes must be a positive integer`);
      '';
      expect = [
        "const DEFAULT_STREAM_IDLE_TIMEOUT_MS = 3600000;"
        "const streamIdleTimeoutMs = source.streamIdleTimeoutMs ?? 3600000;"
      ];
    }
    {
      kind = "diff";
      target = "dsh-llm-deepseek/lib/index.js";
      diff = ''
        --- a/lib/index.js
        +++ b/lib/index.js
        @@ -38,7 +38,7 @@
         /** Provider hard encoded-byte limit for one request image. */
         const MAX_IMAGE_BYTES = 32 * 1024 * 1024;
         /** Default maximum idle interval while an adapter stream read is outstanding. */
        -const DEFAULT_STREAM_IDLE_TIMEOUT_MS = 3e5;
        +const DEFAULT_STREAM_IDLE_TIMEOUT_MS = 3600000;
         /** Default combined request/response context capacity. */
         const DEFAULT_CONTEXT_WINDOW = 1e6;
         /** Default per-request output-token cap. */
        @@ -422,7 +422,7 @@
         	if (config.thinking === "disabled" && config.reasoningEffort !== void 0 && config.reasoningEffort !== "off") throw new Error("llm-deepseek: only reasoningEffort \"off\" can be configured when thinking is disabled");
         	if (config.defaultContextWindow !== void 0 && (!Number.isInteger(config.defaultContextWindow) || config.defaultContextWindow <= 0)) throw new Error("llm-deepseek: defaultContextWindow must be a positive integer");
         	if (config.maxTokens !== void 0 && (!Number.isSafeInteger(config.maxTokens) || config.maxTokens <= 0)) throw new Error("llm-deepseek: maxTokens must be a positive safe integer");
        -	const streamIdleTimeoutMs = config.streamIdleTimeoutMs ?? 3e5;
        +	const streamIdleTimeoutMs = config.streamIdleTimeoutMs ?? 3600000;
         	if (!Number.isFinite(streamIdleTimeoutMs) || streamIdleTimeoutMs <= 0 || streamIdleTimeoutMs > MAX_TIMER_DELAY_MS) throw new Error(`llm-deepseek: streamIdleTimeoutMs must be a positive finite number no greater than ''${MAX_TIMER_DELAY_MS}`);
         	const maxRequestFilesBytes = config.maxRequestFilesBytes ?? 134217728;
         	if (!Number.isSafeInteger(maxRequestFilesBytes) || maxRequestFilesBytes <= 0) throw new Error("llm-deepseek: maxRequestFilesBytes must be a positive safe integer");
      '';
      expect = [
        "const DEFAULT_STREAM_IDLE_TIMEOUT_MS = 3600000;"
        "const streamIdleTimeoutMs = config.streamIdleTimeoutMs ?? 3600000;"
      ];
    }
    {
      kind = "diff";
      target = "dsh-llm-pi-ai/lib/provider-row.js";
      diff = ''
        --- a/lib/provider-row.js
        +++ b/lib/provider-row.js
        @@ -649,7 +649,7 @@
         //#endregion
         //#region lib/types/config.js
         /** Default maximum idle interval while an adapter stream read is outstanding. */
        -const DEFAULT_STREAM_IDLE_TIMEOUT_MS = 3e5;
        +const DEFAULT_STREAM_IDLE_TIMEOUT_MS = 3600000;
         /**
         * Default cap on aggregate base64 image payload, excluding text, tools, and
         * JSON overhead. Retained image count depends on actual encoded sizes;
        @@ -845,7 +845,7 @@
         		if (source.baseURL !== void 0 && source.baseURL.length === 0) throw new Error(`llm-pi-ai: provider "''${provider}" has an empty baseURL`);
         		if (source.displayName !== void 0 && source.displayName.length === 0) throw new Error(`llm-pi-ai: provider "''${provider}" has an empty displayName`);
         		assertValidHeaders(provider, source.headers);
        -		const streamIdleTimeoutMs = source.streamIdleTimeoutMs ?? 3e5;
        +		const streamIdleTimeoutMs = source.streamIdleTimeoutMs ?? 3600000;
         		if (!Number.isFinite(streamIdleTimeoutMs) || streamIdleTimeoutMs <= 0 || streamIdleTimeoutMs > MAX_TIMER_DELAY_MS) throw new Error(`llm-pi-ai: provider "''${provider}" streamIdleTimeoutMs must be a positive finite number no greater than ''${MAX_TIMER_DELAY_MS}`);
         		const maxRequestImageBytes = source.maxRequestImageBytes ?? 20971520;
         		if (!Number.isSafeInteger(maxRequestImageBytes) || maxRequestImageBytes <= 0) throw new Error(`llm-pi-ai: provider "''${provider}" maxRequestImageBytes must be a positive integer`);
      '';
      expect = [
        "const DEFAULT_STREAM_IDLE_TIMEOUT_MS = 3600000;"
        "const streamIdleTimeoutMs = source.streamIdleTimeoutMs ?? 3600000;"
      ];
    }
    {
      kind = "verify";
      # Only the constant: `?? 3e5` also names the five-minute shell timeout
      # of the bash and pwsh tools, which is a different limit and stays.
      absent = [ "const DEFAULT_STREAM_IDLE_TIMEOUT_MS = 3e5;" ];
    }
  ];
}
