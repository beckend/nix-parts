# A turn that dies does NOT leave the agent dead -- and it is not reported as a
# death either.
#
# TWO halves, one fact: a turn the harness recovers did not fail the agent.
#
# THE REVIVAL
#
# The driver boundary is where a failed turn is contained: it reports the
# failure and parks the agent as idle. Nothing else wakes it -- a wake needs a
# message, and after a failed request there is none -- so the agent stays dead
# while the harness keeps running, and the operator sees a session that
# stopped and has to guess what to write to revive it.
#
# That is not a rare shape. In this repository's own session history the turn
# ends with { kind: 'error' } twelve times, and the cause is always the MODEL
# REQUEST that followed a tool call: nine QUOTA (429, "Usage limit reached for
# 5 hour"), two INVALID_REQUEST (400, "Invalid API parameter") and one
# MODEL_SWITCH_COMPACTION_FAILED. The tool call itself is not what kills the
# turn: of 640 failed (isError) tool results, 523 of their turns completed
# normally -- the agent read the error and carried on -- and of the 19 turns
# that died, every one died of the request that came next, not of the tool.
#
# So the agent is told why the turn died, and the next turn is opened.
#
# The reason is the harness's OWN account of the failure: the same code and the
# same message the turn/end event records, so the agent reads exactly what the
# harness logged (the provider's own 429 or 400 text, for instance). The
# message also says the work was not finished, so the agent reads the history,
# checks whether the actions it took took effect, and continues.
#
# It carries its OWN source kind, for the same reason the other harness
# messages do: a message with source kind 'user' is read as an instruction
# from the operator and carries that authority (dsh-tool-goal's authority
# check takes any open-turn user/message with source kind 'user' as direct
# human input). This is the harness's account of a failure, not the operator's
# instruction.
#
# A cancel is not a failure. The operator (or the parent) asked for the stop,
# and reviving the agent would defeat them -- so a cancelled turn is left
# alone, exactly as before.
#
# The revivals are bounded. A provider that keeps refusing -- a rate limit
# that has not reset, a request it will never accept -- must not be hammered:
# each revival buys another failed request, and a rate-limited provider
# answers a retry with the same refusal. The agent is revived for the first
# three consecutive failures; the fourth leaves it dead, with the reason
# recorded in the transcript, and the operator decides.
#
# Where the count lives: the agent instance, cleared by every turn that
# completes, so the bound counts CONSECUTIVE failures and a healthy agent
# that fails once much later is not punished for an old failure.
#
# THE REPORT
#
# A recovered turn is not reported as an agent failure at all. The failure is
# real and stays in the transcript -- the turn ends with { kind: 'error' } and
# the reason the provider gave, and the UI renders that failed turn from the
# history -- but the NOTIFICATION is withheld, because everyone who hears
# "agent/error" treats it as "this agent is dead":
#
#   * the parent that spawned a subagent would settle the child's tool call as
#     failed (dsh-subagent's observeLocalFailure marks the child failed, and
#     the epoch's stop reason follows);
#   * the goal driver would disarm the goal
#     (dsh-goal-round-driver/src/index.ts:262), so the goal would stop being
#     driven even though the agent is still working;
#   * the headless profile would stop the run
#     (dsh-headless/src/index.ts:384);
#   * the session would raise its error banner
#     (dsh-api-session-controller/src/index.ts:213).
#
# None of that is true when the agent is continuing on its own, so the report
# is withheld at the ONE place it is made -- the agent/error dispatch in
# throwError -- and every listener is covered at once.
#
# The decision has to be made BEFORE the report, because the report and the
# recovery are the same fact. planFailureRecovery decides it (a cancel is not
# a failure; a credential failure is not recoverable, because a retry with the
# same broken credential fails identically and the harness's sign-in prompt
# must not be swallowed), and throwError withholds the report for exactly the
# failure that is being recovered.
#
# If the recovery itself cannot be queued, the agent really is dead: the
# failure is reported after all. The report is withheld for a recovery that
# HAPPENS, never for one that only was planned.
{
  name = "turn-failure-continues";
  summary = "a turn that died tells the agent why, opens the next turn, and is not reported as an agent failure";
  steps = [
    {
      kind = "diff";
      target = "dsh-agent-loop/lib/index.js";
      diff = ''
        --- a/lib/index.js
        +++ b/lib/index.js
        @@ -543,6 +543,56 @@
         		default: return assertNever(cause);
         	}
         }
        +/**
        +* How many consecutive failed turns the agent is revived for.
        +*
        +* A provider that keeps refusing -- a rate limit that has not reset, a request
        +* it will never accept -- must not be hammered: each revival buys another
        +* failed request, and a rate-limited provider answers a retry with the same
        +* refusal. The agent is revived for the first MAX_TURN_FAILURES consecutive
        +* failures; the next one leaves it dead, with the reason recorded in the
        +* transcript, and the operator decides.
        +*/
        +const MAX_TURN_FAILURES = 3;
        +/**
        +* The failure codes a retry cannot fix.
        +*
        +* A credential that is rejected, expired or missing is rejected the same way
        +* on the next attempt, so reviving the agent would only repeat the refusal and
        +* swallow the harness's own reaction to it: the sign-in prompt is driven by an
        +* agent/error carrying ACCOUNT_SIGN_IN_REQUIRED
        +* (dsh-llm-deepseek-account/src/account-tasks.ts:37). These failures are
        +* reported, not recovered.
        +*/
        +const NON_RECOVERABLE_FAILURE_CODES = new Set(["AUTH", "ACCOUNT_SIGN_IN_REQUIRED", "ACCOUNT_TOKEN_INVALID", "INVALID_CREDENTIAL", "MISSING_CREDENTIAL", "NO_CREDENTIAL_STORE"]);
        +/**
        +* The message that tells the agent why its turn died.
        +*
        +* The turn's own failure is the harness's own account of it: the same code and
        +* the same message the turn/end event records, so the agent is told exactly
        +* what the harness logged. The message says the work was not finished, so the
        +* agent reads the history, checks whether the actions it took took effect, and
        +* continues from where the turn stopped.
        +*
        +* It carries its OWN source kind. A message with source kind 'user' is read as
        +* an instruction from the operator and carries that authority (dsh-tool-goal's
        +* authority check takes any open-turn user/message with source kind 'user' as
        +* direct human input); this is the harness's own account, not the operator's.
        +*/
        +function turnFailureContinuation(failure) {
        +	const text = failure.message === void 0 ? "the harness reported no detail" : String(failure.message);
        +	const bounded = text.length > 1000 ? `''${text.slice(0, 1000)}…` : text;
        +	const code = failure.code === void 0 ? "" : ` (code ''${failure.code})`;
        +	return createUserMessage({
        +		content: [{
        +			type: "text",
        +			text: `The previous turn failed before it could finish''${code}: ''${bounded}. The work it was doing was not completed. Read the history to see how far it got, check whether the actions it took actually took effect, and then continue the work from where it stopped.`
        +		}],
        +		source: {
        +			kind: "turn-failure"
        +		}
        +	});
        +}
         /** Drives one session through turn and step boundaries. */
         var ReactLoopAgent = class {
         	loopCtx;
        @@ -553,6 +603,10 @@
         	model;
         	inbox;
         	phase;
        +	/** Consecutive failed turns, counted while the agent lives and cleared by every turn that completes. */
        +	turnFailures;
        +	/** The failure this agent is recovering, when one is planned and the report is withheld. */
        +	failureRecovery;
         	activityDone = Promise.resolve();
         	/** The agent-scoped registration boundary; the lifecycle owner unwinds it after the driver exits. */
         	scope;
        @@ -677,21 +731,68 @@
         			await (activity = this.activityDone);
         		while (activity !== this.activityDone);
         	}
        -	/** Report one failure at its live boundary, then preserve it for driver containment. */
        +	/**
        +	* Report one failure at its live boundary, then preserve it for driver containment.
        +	*
        +	* A failure the harness is going to recover is NOT reported: the agent is not
        +	* failing, it is continuing, and whoever watches the agent must not be told
        +	* otherwise. The parent that spawned a subagent would settle the child's
        +	* tool call as failed, the goal driver would disarm the goal, the headless
        +	* profile would stop the run, and the session would raise its error banner --
        +	* all of them reporting a death that is not happening.
        +	*
        +	* The transcript still records the failure: the turn ends with
        +	* { kind: 'error' } and the reason the provider gave, so the history shows
        +	* what happened and the UI renders the failed turn from it. Only the
        +	* NOTIFICATION is withheld.
        +	*/
         	throwError(error) {
         		const turn = this.phase.kind === "running" ? this.phase.turn : this.phase.lastTurn;
         		const step = this.phase.kind === "running" ? this.phase.step : 0;
        -		this.dispatch.emit("agent/error", {
        +		if (this.failureRecovery === void 0 || this.failureRecovery.error !== error) this.dispatch.emit("agent/error", {
         			turn,
         			step,
         			error
         		});
         		throw error;
         	}
        +	/**
        +	* Decide whether this failure will be recovered by an automatic next turn.
        +	*
        +	* The decision is made BEFORE the failure is reported, because the report and
        +	* the recovery are the same fact: a turn the harness recovers did not fail the
        +	* agent, so the failure is not reported at all (see throwError).
        +	*
        +	* A cancel is not a failure: the operator or the parent asked for the stop,
        +	* and reviving the agent would defeat them.
        +	*
        +	* A credential failure is not recoverable either: a retry with the same broken
        +	* credential fails identically, and the harness has its own reaction to one
        +	* that must not be swallowed.
        +	*/
        +	planFailureRecovery(error) {
        +		this.failureRecovery = void 0;
        +		if (this.lifetimeSignal.aborted) return false;
        +		if (this.phase.kind !== "running") return false;
        +		if (abortedCancelCause(this.phase.abort.signal) !== void 0) return false;
        +		const failure = error instanceof LlmError ? error.failure : void 0;
        +		if (failure !== void 0 && NON_RECOVERABLE_FAILURE_CODES.has(failure.code)) return false;
        +		const failures = (this.turnFailures ?? 0) + 1;
        +		this.turnFailures = failures;
        +		if (failures > MAX_TURN_FAILURES) return false;
        +		this.failureRecovery = { error };
        +		return true;
        +	}
         	async kick() {
         		try {
        -			while (await this.turn());
        -		} catch (_error) {} finally {
        +			while (true) {
        +				const more = await this.turn();
        +				this.turnFailures = 0;
        +				if (!more) break;
        +			}
        +		} catch (error) {
        +			this.reviveAfterFailure(error);
        +		} finally {
         			/* v8 ignore next -- kick owns a running phase until this driver boundary */
         			if (this.phase.kind === "running") {
         				const { turn, wakeRequested } = this.phase;
        @@ -703,6 +804,40 @@
         			}
         		}
         	}
        +	/**
        +	* Keep the agent alive after a turn died.
        +	*
        +	* The driver boundary contains a failed turn: it reports the failure and parks
        +	* the agent as idle. Nothing else wakes it -- a wake needs a message, and
        +	* after a failed request there is none -- so the agent stays dead while the
        +	* harness keeps running, and the operator sees a session that stopped and has
        +	* to guess what to write to revive it.
        +	*
        +	* The agent is told why the turn died, and the next turn is opened, so it can
        +	* read the history and pick the work up.
        +	*/
        +	reviveAfterFailure(error) {
        +		const plan = this.failureRecovery;
        +		this.failureRecovery = void 0;
        +		if (plan === void 0 || plan.error !== error) return;
        +		const failure = error instanceof LlmError ? error.failure : {
        +			message: errorChain(error),
        +			code: "UNKNOWN"
        +		};
        +		try {
        +			this.send(turnFailureContinuation(failure), "next-turn", false);
        +		} catch (recoveryError) {
        +			// The recovery could not be queued, so the agent really is dead: the failure
        +			// is reported after all. The report was withheld for a recovery that happens.
        +			this.dispatch.emit("agent/error", {
        +				turn: this.phase.kind === "running" ? this.phase.turn : this.phase.lastTurn,
        +				step: 0,
        +				error: recoveryError
        +			});
        +			return;
        +		}
        +		this.phase.wakeRequested = true;
        +	}
         	async preStep(target, position) {
         		/* v8 ignore next -- private callers establish the running phase before proposing a step */
         		if (this.phase.kind !== "running") throw new Error(`agent "''${this.id}": pre-step outside running phase`);
        @@ -830,6 +965,7 @@
         				this.throwError(returnError);
         			}
         			if (cause !== void 0) throw error;
        +			this.planFailureRecovery(error);
         			this.throwError(error);
         		} finally {
         			try {
      '';
      expect = [
        "planFailureRecovery(error)"
        "this.failureRecovery = { error };"
        "const MAX_TURN_FAILURES = 3;"
        "kind: \"turn-failure\""
        "this.failureRecovery.error !== error"
      ];
    }
    {
      kind = "verify";
      absent = [
        "} catch (_error) {} finally {"
      ];
    }
  ];
}
