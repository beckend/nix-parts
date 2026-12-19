# A sub-agent says so when its model changes. The harness appends a
# "[model changed: ...]" notice when the route a step runs on differs from the
# last request header, and the listener that appends it --
# `installModelSelection` -- is installed for the Sessions the API session
# controller creates, for ACP and for the headless runtime, but NOT for the
# children the subagent service creates: a child is built by
# `ctx.agents.create`, not by the API session controller, so it never reaches
# `composeAgent`, where the listener is installed.
#
# Without the notice a child's model change is silent: the child keeps
# answering on the new route and its transcript gives no sign that the earlier
# turns were produced by another model. Installing the listener in the child's
# own setup scope gives the child the same notice the root gets.
{
  name = "subagent-model-notice";
  summary = "a child announces its own model switch the way the root does";
  steps = [
    {
      kind = "diff";
      target = "dsh-subagent/lib/index.js";
      diff = ''
        --- a/lib/index.js
        +++ b/lib/index.js
        @@ -14,7 +14,7 @@
         import { SessionLogOffset, SessionSeq } from "@deepseek-ai/dsh-session";
         import { PERSONA_PREFIX_SECTION } from "@deepseek-ai/dsh-system-prompt";
         import { appendChunkedList, chunkedListSchema, iterateChunkedList } from "@deepseek-ai/dsh-chunked-list";
        -import { foldConsumedWorkForEvent } from "@deepseek-ai/dsh-agent";
        +import { foldConsumedWorkForEvent, installModelSelection } from "@deepseek-ai/dsh-agent";
         import { assertNever } from "@deepseek-ai/dsh-util-values";
         import { accessSync, constants, statSync } from "node:fs";
         //#region lib/types/error.js
        @@ -2192,6 +2192,7 @@
         			const { create, childId } = inputs;
         			let structured;
         			const setup = async (childCtx, child) => {
        +				installModelSelection(childCtx);
         				if (inputs.composition.agentPreset !== void 0) await applyChildComposition(childCtx, create?.parent, inputs.composition);
         				if (create !== void 0) {
         					if (inputs.composition.agentPreset !== void 0) child.session.append("agent-preset/selected", { agentPreset: inputs.composition.agentPreset });
      '';
      expect = [
        "import { foldConsumedWorkForEvent, installModelSelection } from \"@deepseek-ai/dsh-agent\";"
        "installModelSelection(childCtx);"
      ];
    }
  ];
}
