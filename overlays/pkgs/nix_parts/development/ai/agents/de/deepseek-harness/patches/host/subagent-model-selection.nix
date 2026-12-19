# A sub-agent changes its OWN model the way the root does. Upstream refuses
# model selection for every session that IS a sub-agent's, in three places:
#
#   * the client hides the `/model` command and locks the composer's model
#     seat -- `sessions.subagentAddress(sessionId) === void 0` is the
#     availability predicate, and it is false for a sub-agent's session;
#   * the command's option loader and its selection handler both throw
#     "model selection is unavailable for addressed subagent sessions";
#   * the host rejects the selection with `session/agent-busy` -- "session <id>
#     is owned by subagent routing" -- because the agent controller's
#     `liveAgent` reports a sub-agent-owned Session as owned elsewhere.
#
# The harness itself never objects. A selection is a plain event on the
# target's own log, the child's agent reads it back, and the child's agent
# loop honours it -- the refusal lives entirely in the client bundle and in
# one host ownership gate. Three patches lift it:
#
#   * browser/subagent-model-selection neutralises the three client sites: the
#     ModelDirectory availability predicate, the `/model` command's own
#     `available` predicate, and the two guards that threw. The first and the
#     third needle match TWO sites each -- upstream writes the same guard
#     twice on the one enormous minified line -- so both replace globally;
#   * host/subagent-model-selection records the selection on the child's OWN
#     log, in every state the child can be in. A RUNNING child has a live
#     Agent and is selected on directly. A child whose run SETTLED has no
#     live Agent -- the Agent registry released it -- but its Session is still
#     durable and appendable, so the selection is appended to it. A child that
#     ran in an EARLIER PROCESS has neither: its Session is persisted but not
#     live, so it is resumed for the one append and released again, and the
#     child is left exactly as it was found. Upstream refused the last two
#     with `session/agent-busy`, because the ordinary resolution resumes a
#     Session and refuses to resume a sub-agent-owned one;
#   * host/subagent-model-notice installs `installModelSelection` in the
#     child's own setup scope. The listener that appends the "[model
#     changed: ...]" notice is installed for the Sessions the API session
#     controller creates, for ACP and for the headless runtime, but NOT for
#     the children the subagent service creates -- a child is built by
#     `ctx.agents.create`, not by the API session controller, so it never
#     reaches `composeAgent`. Without it a child's model change is silent:
#     the child keeps answering on the new route and its transcript gives no
#     sign that the earlier turns were produced by another model.
#
# One deliberate difference from the root. Upstream's `session/selectModel`
# also saves the selection as the DEPLOYMENT-WIDE default, so the root's next
# Session would start on the sub-agent's model: a change aimed at one child
# would silently retarget every Session that follows. The default is now saved
# only for a Session that is not subagent-owned. The root's own selection
# still saves it, unchanged.
#
# 0.2.3-alpha.3 gave the sub-agent its OWN host path, and the client now
# uses it: the ModelDirectory's submit callback routes a sub-agent-owned
# session to `subagents.selectModelByUser` and only a user-owned one to
# `session/selectModel`. Upstream's path records the choice on the child's
# own log (restoring the child for the one append when it is cold), changes
# no message and no default -- so it satisfies the two properties this patch
# exists to guarantee, natively, and the client no longer reaches the
# session controller for a child at all. This patch therefore keeps
# `session/selectModel` correct for every caller that DOES reach it (the
# remote client, the ACP client, a direct API call) rather than for the web
# client's own route. The client half is ../browser/subagent-model-selection.nix.
#
# What is NOT touched: the ownership gate itself stays where it is, so
# prompting, cancelling and queueing a child still belong to subagent
# routing; the command palette for a sub-agent's session still returns an
# empty HOST catalog, and `/model` is a client contribution, so it is listed
# without the host's `agent` lookup being opened to a child; and the child's
# own permission scope, which is fixed when the child starts, is unchanged.
{
  name = "subagent-model-selection";
  summary = "a sub-agent's own model selection lands on the child that owns it";
  steps = [
    {
      kind = "diff";
      target = "dsh-api-session-controller/lib/index.js";
      diff = ''
        --- a/lib/index.js
        +++ b/lib/index.js
        @@ -772,7 +772,12 @@
         	* @returns the normalized selection recorded for the Session, without waiting for default persistence.
         	*/
         	async selectModel(request) {
        -		const agent = await this.resolveAgent(request.sessionId);
        +		const live = this.ctx.agents.get(request.sessionId);
        +		if (live === void 0) {
        +			const observation = await this.ctx.sessionQuery.observeSession(request.sessionId).catch(() => void 0);
        +			if (observation !== void 0 && hasApiSessionSubagentOwner({ header: observation.header })) return this.selectSubagentModel(request.sessionId, request, observation);
        +		}
        +		const agent = live ?? await this.resolveAgent(request.sessionId);
         		return this.agents.serializeImageAdmission(agent, async () => {
         			try {
         				await this.requireModel(request);
        @@ -783,9 +788,11 @@
         				};
         				await this.ctx.llm.resolveCallConfig(selected);
         				agent.model.select(selected);
        -				this.ctx.agentDefaultModel.saveSelection(selected).catch((error) => {
        -					this.ctx.logger.warn(`session-controller: model selection changed for the Session but the default was not saved: ''${String(error)}`);
        -				});
        +				if (!hasApiSessionSubagentOwner(agent.session)) {
        +					this.ctx.agentDefaultModel.saveSelection(selected).catch((error) => {
        +						this.ctx.logger.warn(`session-controller: model selection changed for the Session but the default was not saved: ''${String(error)}`);
        +					});
        +				}
         				return { selected: { ...selected } };
         			} catch (error) {
         				if (remoteErrorOf(error) !== void 0) throw error;
        @@ -797,6 +804,61 @@
         		});
         	}
         	/**
        +	* Record one model selection on a sub-agent's own Session log.
        +	* A sub-agent owns its own route, and the selection belongs on its own log
        +	* -- but it has no live Agent to select on in two cases. Its run SETTLED in
        +	* this process, so the Agent registry released the child's Agent while the
        +	* child's Session stayed durable and appendable. Or the child ran in an
        +	* EARLIER process, so its Session is persisted but not live here at all.
        +	* Upstream refused both with `session/agent-busy` -- "session <id> is owned
        +	* by subagent routing" -- because the ordinary resolution resumes a Session,
        +	* and it refuses to resume a sub-agent-owned one.
        +	*
        +	* The selection is recorded on the child's own log instead: the
        +	* `modelSelection` projection folds it, the composer shows it, and the
        +	* child's next run reads it back as its route. A child whose Session is not
        +	* live is resumed for the one append and released again, so the child is
        +	* left exactly as it was found.
        +	* @param sessionId - the sub-agent's own Session identity.
        +	* @param request - Session identity and requested model selection.
        +	* @param observation - the observed sub-agent-owned Session.
        +	* @returns the normalized selection recorded for the Session.
        +	*/
        +	async selectSubagentModel(sessionId, request, observation) {
        +		try {
        +			await this.requireModel(request);
        +			const selected = {
        +				provider: request.provider,
        +				model: request.model,
        +				...request.reasoningEffort === void 0 ? {} : { reasoningEffort: brandString(request.reasoningEffort) }
        +			};
        +			await this.ctx.llm.resolveCallConfig(selected);
        +			const live = this.ctx.sessions.get(sessionId);
        +			if (live !== void 0) {
        +				live.append("model/selection", selected);
        +				return { selected: { ...selected } };
        +			}
        +			const composition = await this.agents.composeAgent(this.agents.presetForObservation(observation));
        +			const handle = await this.ctx.agents.resume({
        +				resumeSessionId: sessionId,
        +				agentOptions: this.agents.agentOptions(),
        +				setup: composition.setup
        +			});
        +			try {
        +				handle.agent.model.select(selected);
        +			} finally {
        +				await handle.dispose();
        +			}
        +			return { selected: { ...selected } };
        +		} catch (error) {
        +			if (remoteErrorOf(error) !== void 0) throw error;
        +			throw new RemoteError("session/model-unavailable", error instanceof Error ? error.message : String(error), {
        +				provider: request.provider,
        +				model: request.model
        +			});
        +		}
        +	}
        +	/**
         	* Normalize and append a user-owned Session title.
         	* @param request - Session identity and proposed title.
         	* @returns the accepted title and durable event sequence.
      '';
      expect = [
        "const live = this.ctx.agents.get(request.sessionId);"
        "if (observation !== void 0 && hasApiSessionSubagentOwner({ header: observation.header })) return this.selectSubagentModel(request.sessionId, request, observation);"
        "const agent = live ?? await this.resolveAgent(request.sessionId);"
        "if (!hasApiSessionSubagentOwner(agent.session)) {"
        "async selectSubagentModel(sessionId, request, observation) {"
        "live.append(\"model/selection\", selected);"
        "handle.agent.model.select(selected);"
        "await handle.dispose();"
      ];
    }
  ];
}
