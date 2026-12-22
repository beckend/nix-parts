# Manual /compact no longer dies with the HTTP request that started it.
#
# The failure the logs showed: `/compact` in the web GUI ran the whole
# compaction INSIDE the `commands/execute` RPC -- one HTTP POST held open from
# the browser, through the ingress proxy, to the host, for as long as the
# summarization takes (minutes on a large session). The RPC declares
# `cancellation: { parameter: "signal" }`, so when the POST died, the host
# aborted the request-scoped signal, which fused into compactNow's
# operationSignal, which cancelled the summarization request mid-flight. The
# runner's `withAbort` listener was registered before any inner handler, so
# its rejection always won the settle race: the durable `command/done` event
# recorded the bare AbortError verbatim -- "This operation was aborted" --
# and `compaction/end` recorded the same error. Measured on the failing
# sessions: one attempt died 14,998 ms after `compaction/start` -- a
# textbook 15 s ingress route timeout (the GUI is reached through
# 4096.linken-pipeline.lan; Envoy-class defaults are exactly 15 s) -- and a
# second died at 11.1 s, the same death by a shorter path (the operator was
# typing "resume" while the POST hung; a client/proxy disconnect ends it just
# as dead). Automatic compaction never fails this way because it runs inside
# a turn, owning no HTTP request; maki's manual compact never fails this way
# because it runs inside the agent loop under the agent-lifetime cancel token
# and holds no request open either.
#
# The fix follows maki's shape: the command no longer passes the UI request's
# signal into compactNow. A detached controller replaces it, so the wait is
# cancellable by plugin disposal and agent cancellation (runMaintenance's own
# signal still fuses in) but NOT by the death of the HTTP hop. The handler
# reports the real outcome when the compaction settles inside a one-second
# grace window -- including "No compactable history yet." and the busy
# mapping, which still resolve near-instantly -- and otherwise returns a
# background note immediately. The outcome is durable either way: the
# compaction appends its own `compaction/start` / `compaction/end` pair, and
# the timeline already renders it.
#
# Deliberately kept: full-result reporting inside the grace window (fast
# sessions still see "Compacted N history items (~M tokens)." with the
# summary's sourceEventSeq), the idle/busy guard, and the exact
# ManualCompactionError mappings. Deliberately dropped: the
# "Compaction cancelled." branch -- the UI request's signal no longer
# reaches the compaction, so an aborted RPC must not claim a cancellation it
# did not cause.
{
  name = "command-compact-background";
  summary = "manual /compact survives the death of the HTTP request that started it";
  steps = [
    {
      kind = "diff";
      target = "dsh-command-compact/lib/index.js";
      diff = ''
        --- a/lib/index.js
        +++ b/lib/index.js
        @@ -45,14 +45,28 @@
         		default: return assertNever(error.code);
         	}
         }
        +/** Grace window a manual compaction gets to settle before the caller stops waiting on it. */
        +const COMPACTION_REPORT_GRACE_MS = 1000;
        +/** Reported when the compaction outlives the caller's grace window. */
        +const COMPACTION_BACKGROUND_TEXT = "Compaction continues in the background; its outcome lands in the session timeline.";
         /** Execute one argument-free manual compaction request. */
         async function executeCompact(ctx, invocation) {
         	if (invocation.rawInput.trim().length > 0) return {
         		kind: "error",
         		text: USAGE
         	};
        +	const operation = new AbortController();
         	try {
        -		const result = await ctx.compaction.compactNow(invocation.agent, invocation.signal, invocation.commandId);
        +		const compaction = ctx.compaction.compactNow(invocation.agent, operation.signal, invocation.commandId);
        +		const settled = Promise.withResolvers();
        +		compaction.then(settled.resolve, settled.reject);
        +		compaction.catch(() => {});
        +		const finished = await Promise.race([settled.promise.then(() => true), new Promise((resolve) => setTimeout(resolve, COMPACTION_REPORT_GRACE_MS)).then(() => false)]);
        +		if (!finished) return {
        +			kind: "success",
        +			text: COMPACTION_BACKGROUND_TEXT
        +		};
        +		const result = await compaction;
         		if (result === null) return {
         			kind: "success",
         			text: "No compactable history yet."
        @@ -63,10 +77,6 @@
         			sourceEventSeq: result.summarySeq
         		};
         	} catch (error) {
        -		if (invocation.signal.aborted) return {
        -			kind: "error",
        -			text: "Compaction cancelled."
        -		};
         		if (error instanceof ManualCompactionError) return expectedFailure(error);
         		throw error;
         	}
      '';
      expect = [
        "const COMPACTION_REPORT_GRACE_MS = 1000;"
        "const compaction = ctx.compaction.compactNow(invocation.agent, operation.signal, invocation.commandId);"
        "compaction.catch(() => {});"
        "text: COMPACTION_BACKGROUND_TEXT"
        "const result = await compaction;"
      ];
    }
  ];
}
