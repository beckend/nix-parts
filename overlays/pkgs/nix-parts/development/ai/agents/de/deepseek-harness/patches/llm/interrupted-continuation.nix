# An interrupted turn is followed by an AUTOMATIC next turn.
#
# The turn that died is not the one to continue -- it cannot be, the model
# stream went with the process. What the harness owes the agent is the NEXT
# turn, triggered without a human.
#
# The gap was the trigger. The chain is:
#
#   1. the process dies with a tool call in flight; the stored log's tail
#      turn is open, with no tool result for that call;
#   2. the operator reconnects -- the Web client restores its selected
#      session and opens it with session/follow { activate: true }, and the
#      server resumes the agent for it;
#   3. the resume opens the Session data, which closes the orphan turn after
#      the fact: the synthetic closers that answer the dangling call and end
#      the turn are appended to the stored log;
#   4. and there the chain STOPS. The resumed agent is IDLE. Its inbox is
#      empty -- the interrupted turn had already consumed its input -- so no
#      turn opens, the driver is never woken, and the work stops.
#
# Step 4 is the whole problem. A resume publishes an agent; it does not
# start a turn. The only way a turn opens is a message that wakes the driver
# (agent.send(..., wakeup: true) -> wakeDriver), and after a crash there is
# no message: the operator sees a dead agent and has to guess what to write
# to revive it. In this repository's own history that is exactly what
# happened -- the interrupted turn was closed with { kind: 'interrupted' },
# and the next turn began only when a human typed "Your commands caused OOM".
#
# The trigger is added where the interrupted turn is closed, because that is
# the one moment the harness knows the work was cut short. The resume wakes
# the agent it just published with a message that says what happened and asks
# the model to pick the work up. The next turn opens on its own.
#
# The continuation is the AGENT'S OWN input, not a human's, so it carries its
# own source kind. That is not cosmetic: a message with source kind 'user'
# is read as an instruction from the operator, and dsh-tool-goal's authority
# check takes any open-turn user/message with source kind 'user' as direct
# human input (dsh-tool-goal/src/authority.ts:79-83) -- a harness message
# would hand the goal tool the authority only an operator may give. The
# harness's own convention is the same: "An omitted Agent.followup() /
# steer() source resolves to 'user', so non-human producers must supply
# their own source rather than inheriting this authority."
#
# It goes to the next STEP, not the next turn. A step claims every next-step
# message together with one next-turn message (dsh-agent-loop/src/inbox.ts:
# 201-207), so the continuation reaches the model in the SAME step as a
# message the operator sent in the meantime, and no human input is delayed
# behind the agent's own resumption.
#
# THE REBASE ONTO 0.2.3-alpha.4
#
# Alpha.4 moved the interrupted-turn repair. Under alpha.3 the agent loop
# read the stored log itself and computed the closers in its resume path
# (interruptedTurnClosers(persisted)); alpha.4 replaced that whole read with
# the Session data service, and the repair now happens where the data is
# opened (dsh-session-data-persisted's openWrite computes the closers and
# appends them to the stored log), so the agent loop no longer sees them
# being computed and no longer imports interruptedTurnClosers at all.
#
# So the evidence is read from the log the data carries instead: the last
# turn's ending. The closers END a turn with { kind: 'interrupted' } -- that
# is what a crash-orphaned turn is closed with, and it is what
# dsh-session/src/types.ts documents ("A crash-orphaned turn was closed after
# the fact: agent-loop resume appends this closer for a stored log whose last
# turn never ended"). A session whose last turn ended that way is a session
# whose work was cut short, whether this resume closed it or an earlier one
# did -- and in the second case the work is still unfinished, so the agent
# still has to pick it up. Only the LAST turn/end decides: an earlier
# interrupted turn that was already recovered says nothing about the one in
# front of it.
#
# The trigger fires once per interrupted turn and not once per resume: the
# closers are appended to the stored log, so a later resume reads a BALANCED
# log whose last turn ended normally, and wakes nothing.
#
# What this does NOT do: it does not continue the interrupted turn (it
# cannot -- the model stream died with the process), and it does not decide
# that the interrupted tool call must be repeated. The synthetic result the
# resume already appends says the outcome is unknown and tells the model to
# verify external state before retrying; the continuation repeats that
# instruction and asks for the work to continue, and the model decides.
{
  name = "interrupted-continuation";
  summary = "an interrupted turn is followed by an automatic next turn";
  steps = [
    {
      kind = "diff";
      target = "dsh-agent-loop/lib/index.js";
      diff = ''
        --- a/lib/index.js
        +++ b/lib/index.js
        @@ -544,6 +544,58 @@
         		default: return assertNever(cause);
         	}
         }
        +/**
        +* The message that opens the turn after an interrupted one.
        +*
        +* A turn whose process died is closed after the fact: the Session data service
        +* appends the synthetic closers that answer the dangling tool call and end the
        +* turn, and the agent then has NOTHING to do -- the inbox is empty, no turn
        +* opens, and the work stops until a human says something. The operator sees a
        +* dead agent and has to guess what to write.
        +*
        +* The harness can say it: the interrupted call's result is already in the
        +* history, and this message tells the model that the turn was cut short and
        +* that it should pick the work up where it stopped. It is the agent's own
        +* runtime input, not a human's, so it carries its OWN source -- a message
        +* with source kind 'user' would read as an instruction from the operator and
        +* would carry that authority (dsh-tool-goal's authority check takes any
        +* open-turn user/message with source kind 'user' as direct human input).
        +*
        +* It goes to the next STEP rather than the next turn: a step claims every
        +* next-step message together with one next-turn message, so the continuation
        +* reaches the model in the same step as a message the operator sent in the
        +* meantime, and no human input is delayed behind the agent's own resumption.
        +*/
        +function interruptedContinuation() {
        +	return createUserMessage({
        +		content: [{
        +			type: "text",
        +			text: "The previous turn was interrupted: the harness stopped while a tool call was in flight, so that call's outcome is unknown and the turn could not be finished. Its result is in the history above -- read it, check whether the operation actually took effect before repeating it, and then continue the work from where the turn stopped."
        +		}],
        +		source: {
        +			kind: "interrupted-continuation"
        +		}
        +	});
        +}
        +/**
        +* Whether the session's last turn was closed as interrupted.
        +*
        +* An interrupted turn is one the process died in the middle of: the Session
        +* data service closes it after the fact, with the synthetic closers that answer
        +* the dangling tool call and end the turn. The work it was doing was not
        +* finished, and the agent that resumes the session has to pick it up.
        +*
        +* The walk is from the tail backwards, because the closers are the last events
        +* of the log, and only the LAST turn/end decides: an earlier interrupted turn
        +* that was already recovered says nothing about the one in front of it.
        +*/
        +function tailTurnWasInterrupted(data) {
        +	for (let seq = data.seq - 1; seq >= 0; seq--) {
        +		const event = data.eventAt(seq);
        +		if (event.type === "turn/end") return event.data.reason.kind === "interrupted";
        +	}
        +	return false;
        +}
         /** Drives one session through turn and step boundaries. */
         var ReactLoopAgent = class {
         	loopCtx;
        @@ -1797,7 +1849,8 @@
         				if (!this.ownership.isActive()) throw new Error("agent loop is not active");
         				const owned = data;
         				data = void 0;
        -				return await this.initializeAgent(ownerCtx, {
        +				const interrupted = tailTurnWasInterrupted(owned);
        +				const published = await this.initializeAgent(ownerCtx, {
         					session: preparation.session,
         					data: owned,
         					agentOptions: options.agentOptions ?? {},
        @@ -1805,6 +1858,8 @@
         					signal: options.signal,
         					source: "resume"
         				});
        +				if (interrupted) published.agent.send(interruptedContinuation(), "next-step", true);
        +				return published;
         			} finally {
         				preparation?.[Symbol.dispose]();
         				await data?.close().catch(() => {});
      '';
      expect = [
        "function interruptedContinuation() {"
        "kind: \"interrupted-continuation\""
        "published.agent.send(interruptedContinuation(), \"next-step\", true);"
        "function tailTurnWasInterrupted(data) {"
      ];
    }
  ];
}
