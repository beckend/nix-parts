# The model route of every model API call is resolved by ONE common
# function, read at the moment that call's route is decided.
#
# Upstream resolves the selection ONCE per STEP: the agent loop's `preStep`
# reads `AgentModel.current()` and hands the result to `step()` as
# `decision.selection`, and every attempt of that step reuses it. A step is
# not one API call, though -- it is one API call plus whatever recovery the
# provider asks for, and the attempt loop is where the harness retries:
#
#   while (true) {
#       const { config, preparedCall } = await this.prepareRequest(turn, step, decision.selection, signal);
#       ...
#       if (action?.kind !== "retry") throw ...;
#       continue;                       // <- the SAME decision, the SAME route
#   }
#
# So the route was decided once, before the first attempt, and a selection
# recorded afterwards was ignored -- by that step AND by every retry inside
# it. With the retry policy this tree carries (100 retries, a backoff capped
# at five minutes) a retry can sit in its wait for minutes, and the operator's
# `/model` change would not reach the request that finally goes out.
#
# The route is now resolved PER ATTEMPT, through one common function:
# `resolveCurrentSelection(agent, fallback)` in `@deepseek-ai/dsh-agent`,
# which reads the Agent's LIVE selection. `prepareRequest` turns that
# selection into the request's provider, model and reasoning effort, so the
# resolution happens exactly where the call's route is decided -- and the
# `request/header` the step logs afterwards (`buildRequest`) is the route
# that was actually sent, because it is logged from the very same resolved
# config. The log never disagrees with the wire.
#
# The system prompt follows the same read: the context is refreshed with the
# selection resolved for THIS attempt, so the `provider` and `model`
# variables the prompt exposes name the model the call actually uses.
#
# The model-switch notice follows too. `installModelSelection` compares the
# last request header with the selection to decide whether to append the
# "[model changed: ...]" notice, and it compared the pre-step payload -- a
# selection captured before the attempt. It reads the live selection now, so
# the notice names the model the call runs on.
#
# The AUXILIARY model calls follow the same rule. The compaction summary and
# the session title are model API calls too, and they used their own routes:
# the title took the route of the last request header, and the compaction
# took the route that last ANSWERED -- upstream's reason being that "the route
# that last answered already accepted this history", since the summarizer
# replays the conversation prefix and the newest model may not have accepted
# it. Both now resolve the CURRENT selection through the same common
# function, and both keep their fallbacks: the title falls back to the route
# it was given, and the compaction falls back to the route that last
# answered, then to the latest header, then to the agent options. An
# EXPLICIT configuration still wins over the selection in both: a configured
# `summarizationProvider`/`summarizationModel` for the compaction, and the
# configured `provider`/`model` for the title.
#
# What is NOT changed: the selection is still a durable event on the session
# log, the deployment default is untouched, and the `agent/request` waterfall
# still may not propose a route of its own (the guard that rejects it now
# names the request preparation, which is where the route is fixed).
#
# THE REBASE ONTO 0.3.0-alpha.1
#
# 0.3.0-alpha.1 reworked the agent loop's import block: `dsh-session` split
# into `dsh-session-store` and `dsh-session`, and the brand and crypto
# imports are gone. The diff's first hunk matched that import block, so the
# whole diff against `dsh-agent-loop` was refused -- "does not apply; upstream
# changed it, nothing patched" -- and none of its four hunks ran, because a
# diff applies as a unit. The other three diffs in this patch (against
# `dsh-agent`, `dsh-compaction-basic` and `dsh-session-title`) were refused by
# neither the import block nor anything else, and applied unchanged.
#
# The three behavioural hunks were re-anchored, and the code they carry is
# the same code: the pre-step read is still `this.model.current()`, the
# attempt loop still prepares the request from `decision.selection`, and the
# `agent/request` guard still throws the same two messages -- with the
# wording this patch chose, which names the request preparation rather than
# the step preparation.
{
  name = "current-model-selection";
  summary = "every model API call resolves the current model selection at the call";
  steps = [
    {
      kind = "diff";
      target = "dsh-agent/lib/index.js";
      diff = ''
        --- a/lib/index.js
        +++ b/lib/index.js
        @@ -201,6 +201,21 @@
         		return state.pending ?? state.lastUsed;
         	}
         };
        +/**
        +* Resolve the model selection in force for one model API call.
        +* The ONE read path every model API call uses: the Agent's LIVE selection,
        +* read at the moment that call's route is decided. A selection recorded while
        +* an earlier call was in flight -- by `/model`, by the composer's model menu,
        +* by a plugin -- is therefore in force for the NEXT call rather than for the
        +* next step.
        +* @param agent - the Agent that owns the call.
        +* @param fallback - the selection to use when the Agent has none recorded.
        +* @returns the selection in force now, or the fallback when there is none.
        +*/
        +function resolveCurrentSelection(agent, fallback) {
        +	const selection = agent?.model?.current?.();
        +	return selection === undefined ? fallback : selection;
        +}
         function routeLabel(route, other) {
         	return route.provider === other.provider ? route.model : `''${route.provider}/''${route.model}`;
         }
        @@ -235,7 +250,8 @@
         		if (decision.kind === "reject" || signal.aborted) return decision;
         		if (decision.messages.length === 0 && (step === 1 || messages.length > 0)) return decision;
         		const previous = agent.session.requestHeader()?.config;
        -		if (previous === void 0 || modelSelection.provider === previous.provider && modelSelection.model === previous.model) return decision;
        +		const current = resolveCurrentSelection(agent, modelSelection);
        +		if (previous === void 0 || current.provider === previous.provider && current.model === previous.model) return decision;
         		const admitted = decision.messages;
         		const snapshot = admitted.findIndex((message) => "form" in message.source && message.source.form === "snapshot");
         		const at = snapshot === -1 ? admitted.length : snapshot;
        @@ -243,7 +259,7 @@
         			...decision,
         			messages: [
         				...admitted.slice(0, at),
        -				modelSwitchNotice(previous, modelSelection),
        +				modelSwitchNotice(previous, current),
         				...admitted.slice(at)
         			]
         		};
        @@ -832,4 +848,4 @@
         	}
         };
         //#endregion
        -export { AgentModel, AgentRegistry, AgentRegistry as default, agentCarrier, agentEvents, assembleContextFor, emitAgentEvent, foldConsumedWork, foldConsumedWorkForEvent, installModelSelection, modelSelectionProjectionDefinition };
        +export { AgentModel, AgentRegistry, AgentRegistry as default, agentCarrier, agentEvents, assembleContextFor, emitAgentEvent, foldConsumedWork, foldConsumedWorkForEvent, installModelSelection, modelSelectionProjectionDefinition, resolveCurrentSelection };
      '';
      expect = [
        "function resolveCurrentSelection(agent, fallback) {"
        "const current = resolveCurrentSelection(agent, modelSelection);"
        "modelSelectionProjectionDefinition, resolveCurrentSelection };"
      ];
    }
    {
      kind = "diff";
      target = "dsh-agent-loop/lib/index.js";
      diff = ''
        --- a/lib/index.js
        +++ b/lib/index.js
        @@ -1,6 +1,6 @@
         import { Service } from "@deepseek-ai/cordis";
         import z from "@deepseek-ai/schemastery";
        -import { AgentModel, agentEvents, assembleContextFor, modelSelectionProjectionDefinition } from "@deepseek-ai/dsh-agent";
        +import { AgentModel, agentEvents, assembleContextFor, modelSelectionProjectionDefinition, resolveCurrentSelection } from "@deepseek-ai/dsh-agent";
         import { SessionPreparation, canonicalHeader, headerEquals } from "@deepseek-ai/dsh-session-store";
         import { AssistantStreamAccumulator, BlockAssembler, LlmError, createAssistantMessage, createDeveloperMessage, createUserMessage, errorChain, markAgentLoopRequest } from "@deepseek-ai/dsh-llm";
         import { assertNever, deepEqualJson, deepFreeze } from "@deepseek-ai/dsh-util-values";
        @@ -894,7 +894,7 @@
         		if (this.phase.kind !== "running") throw new Error(`agent "''${this.id}": pre-step outside running phase`);
         		const signal = this.phase.abort.signal;
         		const claimed = this.inbox.claim(target, position.turn);
        -		const selection = this.model.current();
        +		const selection = resolveCurrentSelection(this);
         		if (selection === void 0) throw new Error(`agent "''${this.id}" has no provider/model: set AgentOptions.provider and AgentOptions.model or record a model selection`);
         		const toolStep = ToolStep.capture(this.loopCtx.tools, this);
         		const assembly = await this.loopCtx.systemPrompt.assemble({
        @@ -1042,10 +1042,11 @@
         		const { assembly } = decision;
         		let firstAttempt = true;
         		while (true) {
        -			const { config, preparedCall } = await this.prepareRequest(turn, step, decision.selection, signal);
        +			const selection = resolveCurrentSelection(this, decision.selection);
        +			const { config, preparedCall } = await this.prepareRequest(turn, step, selection, signal);
         			const sections = renderContextSections(this.loopCtx.systemPrompt.refreshContext(assembly, {
         				...assembleContextFor(this, signal),
        -				modelSelection: decision.selection
        +				modelSelection: selection
         			}));
         			const context = this.runtimeContext.project(sections);
         			signal.throwIfAborted();
        @@ -1248,8 +1249,8 @@
         			signal
         		}, () => Promise.resolve(seedConfig));
         		signal.throwIfAborted();
        -		if (proposedConfig.provider !== selection.provider || proposedConfig.model !== selection.model) throw new Error(`agent "''${this.id}": agent/request proposed "''${proposedConfig.provider}/''${proposedConfig.model}" after step preparation fixed "''${selection.provider}/''${selection.model}"; use agent.model.select() before step preparation`);
        -		if (proposedConfig.reasoningEffort !== selection.reasoningEffort) throw new Error(`agent "''${this.id}": agent/request proposed reasoning effort "''${proposedConfig.reasoningEffort ?? "adapter default"}" after step preparation fixed "''${selection.reasoningEffort ?? "adapter default"}"; use agent.model.select() before step preparation`);
        +		if (proposedConfig.provider !== selection.provider || proposedConfig.model !== selection.model) throw new Error(`agent "''${this.id}": agent/request proposed "''${proposedConfig.provider}/''${proposedConfig.model}" after the request was prepared for "''${selection.provider}/''${selection.model}"; use agent.model.select() before the request is prepared`);
        +		if (proposedConfig.reasoningEffort !== selection.reasoningEffort) throw new Error(`agent "''${this.id}": agent/request proposed reasoning effort "''${proposedConfig.reasoningEffort ?? "adapter default"}" after the request was prepared for "''${selection.reasoningEffort ?? "adapter default"}"; use agent.model.select() before the request is prepared`);
         		let config;
         		let preparedCall;
         		try {
      '';
      expect = [
        "const selection = resolveCurrentSelection(this);"
        "const selection = resolveCurrentSelection(this, decision.selection);"
        "modelSelectionProjectionDefinition, resolveCurrentSelection } from \"@deepseek-ai/dsh-agent\";"
      ];
    }
    {
      kind = "diff";
      target = "dsh-compaction-basic/lib/index.js";
      diff = ''
        --- a/lib/index.js
        +++ b/lib/index.js
        @@ -7,6 +7,7 @@
         import { randomUUID } from "node:crypto";
         import { isDeepStrictEqual } from "node:util";
         import { brandString } from "@deepseek-ai/dsh-brand";
        +import { resolveCurrentSelection } from "@deepseek-ai/dsh-agent";
         import { SessionSeq } from "@deepseek-ai/dsh-session";
         //#region lib/types/answered-route.js
         /**
        @@ -789,14 +790,17 @@
         }
         /**
         * Resolve the route that summarizes the conversation and selects its policy
        -* override. The route that last answered already accepted this history; the
        -* latest header may name a route whose only request overflowed.
        -* @param agent - supplies the latest header and the live fallback options.
        +* override. The Agent's CURRENT selection comes first: the summary is one
        +* more model API call, and it must run on the model the session is using now.
        +* The route that last answered already accepted this history, and the latest
        +* header may name a route whose only request overflowed, so both remain as
        +* fallbacks for an Agent with no live selection.
        +* @param agent - supplies the current selection, the latest header, and the live fallback options.
         * @param answered - route recorded on the latest assistant message; `null` before the first one.
        -* @returns the first complete route among `answered`, the latest header, and the agent options.
        +* @returns the first complete route among the current selection, `answered`, the latest header, and the agent options.
         */
         function conversationTarget(agent, answered) {
        -	return completeRoute(answered ?? void 0) ?? routedTarget(agent.session) ?? completeRoute(agent.options);
        +	return completeRoute(resolveCurrentSelection(agent)) ?? completeRoute(answered ?? void 0) ?? routedTarget(agent.session) ?? completeRoute(agent.options);
         }
         const thresholdRatioSchema = z.number();
         const headroomTokensSchema = z.number().step(1).min(0);
        @@ -947,9 +951,9 @@
         	* Summarize the replayed conversation region through a direct one-shot
         	* `ctx.llm.stream()` call whose prefix reuses the conversation's own system
         	* prompt, tools, and messages so the provider's KV cache is not invalidated.
        -	* Without a configured summary target the call goes to the route recorded
        -	* on the latest assistant message, then the latest request header, then the
        -	* agent options. A model selected for a later request is not used.
        +	* Without a configured summary target the call goes to the Agent's CURRENT
        +	* model selection, then to the route recorded on the latest assistant
        +	* message, then the latest request header, then the agent options.
         	* Override this sole hook for a template or remote summarizer.
         	* @param input - replayed conversation prefix (system, tools, and leading messages) to condense.
         	* @param agent - supplies the session history, fallback model, and session id.
      '';
      expect = [
        "import { resolveCurrentSelection } from \"@deepseek-ai/dsh-agent\";"
        "return completeRoute(resolveCurrentSelection(agent)) ?? completeRoute(answered ?? void 0)"
      ];
    }
    {
      kind = "diff";
      target = "dsh-session-title/lib/index.js";
      diff = ''
        --- a/lib/index.js
        +++ b/lib/index.js
        @@ -5,6 +5,7 @@
         import { isAgentLoopRequest } from "@deepseek-ai/dsh-llm";
         import { assertNever, deepFreeze } from "@deepseek-ai/dsh-util-values";
         import { SessionSeq } from "@deepseek-ai/dsh-session";
        +import { resolveCurrentSelection } from "@deepseek-ai/dsh-agent";
         //#region lib/types/normalize.js
         /** Title text normalization and UTF-8-safe truncation. */
         /** Operating-system-command escape sequences, including unterminated tails. */
        @@ -470,10 +471,15 @@
         			const events = session.snapshotEvents();
         			const messages = collectSessionTitleMessages(events, work.throughSeq);
         			const currentTitle = foldSessionTitle(events);
        +			const live = resolveCurrentSelection(this.ctx.agents.get(session.id));
        +			const effective = live === void 0 ? route : {
        +				provider: live.provider,
        +				model: live.model
        +			};
         			const result = await work.registration.provider.generate({
         				session,
         				messages,
        -				...route === void 0 ? {} : { route },
        +				...effective === void 0 ? {} : { route: effective },
         				...currentTitle === void 0 ? {} : { currentTitle },
         				signal: work.signal
         			});
      '';
      expect = [
        "import { resolveCurrentSelection } from \"@deepseek-ai/dsh-agent\";"
        "const live = resolveCurrentSelection(this.ctx.agents.get(session.id));"
        "...effective === void 0 ? {} : { route: effective },"
      ];
    }
  ];
}
