# A model switch during a retry wait now ends the wait. The route itself is
# read only where the request is sent.
#
# The executor -- the dsh-llm-retry plugin, which dsh-base registers for every
# profile -- runs the provider's retry policy on the agent loop's request-error
# hook. Its backoff() appends the durable `llm/retry` event, sleeps the whole
# computed delay through cancellableDelay(), and only then returns the retry
# decision. The sleep is cancellable by the turn's abort signal and by plugin
# disposal, and by NOTHING else -- a model switch recorded during the wait
# changed nothing until the full schedule ran out, and under the retry policy
# this tree carries that schedule grows to minutes fast -- 32s by the seventh
# attempt, the five-minute cap from the eleventh on. An operator who switches
# models while the banner counts down therefore watches the old countdown run
# to zero before the new route is tried; the only escape was aborting the turn
# and resending it.
#
# The executor still owns ONE thing here -- the wait -- and never the route.
# The route of the request is resolved by the attempt loop right before it is
# prepared and streamed (the companion patch llm/current-model-selection), so
# whatever the selection says at send time is what goes out; nothing in this
# patch reads the selection in order to choose a route.
#
# What changed is when the wait ends:
#
#   * ONCE, when the retry is scheduled -- the moment it becomes the request
#     about to be sent -- the current selection is compared against the failed
#     route (the failed attempt's request header). A switch recorded between
#     the failure and the scheduling skips the delay outright: the wait belonged
#     to the route that failed, and that route is no longer the one going out.
#   * DURING the wait there is no polling. The executor subscribes to the
#     session's `session/event` stream -- the same subscription
#     dsh-session-persistence-jsonl and dsh-token-meter, hosted by the same
#     carrier, already use -- and ends the wait the moment a `model/selection`
#     event lands whose provider/model differs from the failed route. The next
#     attempt then resolves the selection and sends on it.
#
# Two deliberate non-cuts:
#
#   * An effort-only `model/selection` does not end the wait. The delay was
#     sized for the route that failed, and a reasoning-effort change does not
#     name a healthier route -- the provider is as down as it was. The event is
#     still folded into the selection projection, so the send-time read picks
#     the effort up.
#   * Neither does a selection back to the failed route: that is the route the
#     schedule was built for, so the delay resumes its course.
#
# The durable `llm/retry` event still records the computed delay -- it is the
# schedule, and upstream records it the same way before a wait it may never
# finish. An early end simply does not use all of it.
#
# Aborts are unchanged: backoff's `signal` argument is the fused signal
# upstream's recover() builds from the turn's abort and the executor fiber's
# (`AbortSignal.any([signal, ctx.fiber.signal])`), so it still ends the wait
# with no retry decision, and the listener is removed on every way out of
# the wait.
#
# The file ships ONE runtime copy. The package's lib/types/index.js is a
# tsc-built duplicate of the same code, but the exports map never resolves to
# it ("." is lib/index.js, "./types" is lib/types/types.js), so it is dead at
# runtime and is left at upstream's bytes.
#
# The diff is regenerated against 0.4.1-alpha.1's bundle: upstream moved the
# fused-signal creation out of backoff (recover() fuses the turn abort with
# ctx.fiber.signal and passes the result down), removed the tracked-wait
# region the previous edition anchored on, and wrote the wait as
# `cancellableDelay(delayMs, signal)`. The patch's intent is unchanged; only
# its anchors and the signal the wait rides are new.
{
  name = "retry-follows-model";
  summary = "a model switch ends a retry wait; the route is read at send";
  steps = [
    {
      kind = "diff";
      target = "dsh-llm-retry/lib/index.js";
      diff = ''
        --- a/lib/index.js
        +++ b/lib/index.js
        @@ -80,6 +80,11 @@
         		signal.addEventListener("abort", onAbort, { once: true });
         	});
         }
        +function routeKeyOf(selection) {
        +	return selection === void 0 ? null : `''${selection.provider}/''${selection.model}`;
        +}
        +/** A model switch must hold still this long before the wait it triggers ends: rapid toggles must not thrash retries. */
        +const RETRY_SWITCH_DEBOUNCE_MS = 5000;
         const llmRetryStateSchema = z$1.record(z$1.string(), z$1.object({
         	retry: z$1.number().int().nonnegative(),
         	retryId: z$1.string()
        @@ -116,7 +121,27 @@
         		}
         	});
         	const random = internals.random ?? Math.random;
        +	async function waitForRouteChange(delayMs, fusedSignal, session, failedRoute) {
        +		let dispose = void 0;
        +		let debounceTimer = void 0;
        +		const changed = new Promise((resolve) => {
        +			dispose = ctx.on("session/event", (eventSession, event) => {
        +				if (eventSession.id !== session.id || event.type !== "model/selection") return;
        +				if (routeKeyOf(event.data) === failedRoute) return;
        +				clearTimeout(debounceTimer);
        +				debounceTimer = setTimeout(resolve, RETRY_SWITCH_DEBOUNCE_MS);
        +			});
        +		});
        +		try {
        +			const expired = await Promise.race([cancellableDelay(delayMs, fusedSignal), changed.then(() => false)]);
        +			return expired === true ? "delay" : fusedSignal.aborted ? "aborted" : "switch";
        +		} finally {
        +			dispose?.();
        +			clearTimeout(debounceTimer);
        +		}
        +	}
         	async function backoff(agent, turn, step, failure, provider, policy, policyKey, retry, retryId, delayMs, signal) {
        +		const failedRoute = routeKeyOf(agent.session.requestHeader()?.config);
         		const eventData = policy.mode === "normal" ? {
         			retryId,
         			turn,
        @@ -140,7 +165,9 @@
         			failure
         		};
         		agent.session.append("llm/retry", eventData);
        -		if (!await cancellableDelay(delayMs, signal)) return;
        +		const currentRoute = routeKeyOf(agent.model?.current?.());
        +		const waitMs = currentRoute !== null && currentRoute !== failedRoute ? 0 : delayMs;
        +		if (await waitForRouteChange(waitMs, signal, agent.session, failedRoute) === "aborted") return;
         		agent.session.append("llm/retry-started", {
         			retryId,
         			turn,
      '';
      expect = [
        "function routeKeyOf(selection) {"
        "const RETRY_SWITCH_DEBOUNCE_MS = 5000;"
        "async function waitForRouteChange(delayMs, fusedSignal, session, failedRoute) {"
        "const failedRoute = routeKeyOf(agent.session.requestHeader()?.config);"
        "const waitMs = currentRoute !== null && currentRoute !== failedRoute ? 0 : delayMs;"
        "if (await waitForRouteChange(waitMs, signal, agent.session, failedRoute) === \"aborted\") return;"
        "clearTimeout(debounceTimer);"
      ];
    }
  ];
}
