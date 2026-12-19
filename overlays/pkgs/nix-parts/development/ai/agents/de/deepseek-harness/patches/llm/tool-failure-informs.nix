# A failed tool call ALWAYS tells the agent why, and the turn CONTINUES.
#
# A tool call the model made must leave the agent with an answer on EVERY
# branch of execution: the agent reads why the call did not succeed, and the
# turn keeps running so the model can react to it.
#
# Most branches already do this. The tool body throws and the pipeline turns
# it into an error result (dsh-tools/src/pipeline.ts:346-357 -> :797-804); a
# refused call, a guard denial, a policy block, a timeout, an abort before
# dispatch and an abort during the body each settle an error result of their
# own; the batch commits them with session.append('tool/result', ...)
# (dsh-tools/src/batch.ts:252-269) and the loop carries on, because the step
# returns null -- no step-end reason -- when nothing concluded the turn
# (dsh-agent-loop/src/agent.ts:578, :356-359, :377-382). The loop never even
# looks at the error flag: grep -rn "isError" over the agent loop's sources
# finds nothing.
#
# ONE branch did not. The tool execution's OWN failure -- the batch's
# scheduler failing, or the registry being unavailable before the batch even
# starts -- left the calls it never reached with NO RESULT AT ALL. The step
# then threw, the turn ended with { kind: 'error' }, and the model was never
# told what happened: it held a tool call with no answer, and the turn was
# over. The calls that had been reached kept their results, so the transcript
# showed a half-answered step.
#
# The step is where both halves of the requirement are decided, so the step is
# where this is patched. The failure is turned into an error result for every
# call the execution left unanswered -- carrying the failure's own text, so
# the agent reads the same reason the harness logged -- and the step then
# returns null, so the turn CONTINUES and the model gets another request in
# which to react.
#
# The result is built here rather than with the harness's own
# createToolResultMessage because that helper lives in @deepseek-ai/dsh-llm and
# importing it would rewrite the agent loop's import line -- which the
# llm/current-model-selection patch already rewrites, and two diffs against
# one file cannot both be written against the pristine bundle. The message is
# built from what the loop already imports (brandString, randomUUID,
# deepFreeze) and has the same shape the helper produces: a tool-role message
# with a tool source, the call id, the content, and isError true. The session's
# own validation wants exactly that (dsh-session/src/surface.ts:212-219: an
# error field requires message.isError === true), and the id is the same
# branded UUID the helper would have minted.
#
# The price is that a broken tool machinery no longer ends the turn loudly.
# The model sees the failure, and it may call the tool again -- and see the
# same failure, and again, until the turn's own limits stop it. That is the
# trade the requirement asks for: the agent is told, and it decides.
#
# The one branch this does NOT change is the tool call that was INTERRUPTED
# -- recorded as started, with no result ever written, because the process
# died with the call in flight. That is not a branch of the tool call's
# execution but of the process's life: the model stream died with it, so the
# turn cannot be continued by anyone. It is already reported: the resume
# appends a synthetic result whose text names the cause and tells the model to
# verify external state before retrying (dsh-session/src/repair.ts:32-41), and
# the next turn starts with that result in the history, so the agent
# continues. What it cannot do is continue the SAME turn, and that is a
# property of the crash rather than a gap in the reporting.
{
  name = "tool-failure-informs";
  summary = "a failed tool call always tells the agent why, and the turn continues";
  steps = [
    {
      kind = "diff";
      target = "dsh-agent-loop/lib/index.js";
      diff = ''
        --- a/lib/index.js
        +++ b/lib/index.js
        @@ -984,9 +984,10 @@
         					for (const context of result.additionalContexts) this.inbox.splice("next-step", this.inbox.nextStep.length, 0, [context]);
         					return result.concluded ? { kind: "completed" } : null;
         				} catch (error) {
        -					if (!(error instanceof ToolBatchExecutionError)) throw error;
        -					for (const context of error.partial.additionalContexts) this.inbox.splice("next-step", this.inbox.nextStep.length, 0, [context]);
        -					throw error.cause;
        +					const cause = error instanceof ToolBatchExecutionError ? error.cause : error;
        +					if (error instanceof ToolBatchExecutionError) for (const context of error.partial.additionalContexts) this.inbox.splice("next-step", this.inbox.nextStep.length, 0, [context]);
        +					this.recordToolFailures(toolCalls, error instanceof ToolBatchExecutionError ? error.partial.results.map(({ callId }) => callId) : [], cause, turn, step);
        +					return null;
         				}
         			} catch (error) {
         				if (!live.ended) live.abandon();
        @@ -994,6 +995,57 @@
         			}
         		}
         	}
        +	/**
        +	 * Record an error result for every tool call the tool execution left
        +	 * unanswered.
        +	 *
        +	 * A tool call the model made MUST leave the agent with a result that says
        +	 * why it did not succeed, on EVERY branch of execution. The tool execution's
        +	 * own failure is such a branch: the calls it never reached have no result at
        +	 * all, so the model would hold a tool call with no answer, the step would
        +	 * throw, and the turn would end with the agent never told what happened.
        +	 *
        +	 * The recorded result carries the failure's own text, so the agent reads the
        +	 * same reason the harness logged, and the step returns null -- no step-end
        +	 * reason -- so the turn CONTINUES and the model gets another request in
        +	 * which to react to it.
        +	 * @param toolCalls - the calls the model asked for, in model order.
        +	 * @param answered - the call ids the tool execution already settled.
        +	 * @param cause - the failure the tool execution ran into.
        +	 * @param turn - the turn the step belongs to.
        +	 * @param step - the step the calls belong to.
        +	 */
        +	recordToolFailures(toolCalls, answered, cause, turn, step) {
        +		const message = errorChain(cause);
        +		const info = {
        +			name: cause instanceof Error && cause.name !== "" ? cause.name : "ToolExecutionError",
        +			code: cause instanceof Error && typeof cause.code === "string" && cause.code !== "" ? cause.code : "TOOL_EXECUTION_FAILED"
        +		};
        +		for (const call of toolCalls) {
        +			if (answered.includes(call.id)) continue;
        +			this.session.append("tool/result", {
        +				turn,
        +				step,
        +				message: deepFreeze({
        +					id: brandString(randomUUID()),
        +					role: "tool",
        +					source: {
        +						kind: "tool",
        +						callId: call.id
        +					},
        +					toolCallId: call.id,
        +					content: [{
        +						type: "text",
        +						text: `Error: ''${message}`
        +					}],
        +					isError: true
        +				}),
        +				error: info
        +			}, {
        +				surfaceOp: "append"
        +			});
        +		}
        +	}
         	/** Resolve request config for the step's selection and bind its adapter before admitting model-visible input. */
         	async prepareRequest(turn, step, selection, signal) {
         		const { session } = this;
      '';
      expect = [
        "this.recordToolFailures(toolCalls, error instanceof ToolBatchExecutionError ? error.partial.results.map(({ callId }) => callId) : [], cause, turn, step);"
        "recordToolFailures(toolCalls, answered, cause, turn, step) {"
        "text: `Error: \${message}`"
      ];
    }
    {
      kind = "verify";
      absent = [
        "throw error.cause;"
      ];
    }
  ];
}
