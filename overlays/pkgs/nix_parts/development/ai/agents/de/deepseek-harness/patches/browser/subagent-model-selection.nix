# A sub-agent changes its OWN model the way the root does. Upstream refuses
# model selection for every session that IS a sub-agent's: the client hides the
# /model command, locks the composer's model seat, and both the option loader
# and the selection handler throw "model selection is unavailable for addressed
# subagent sessions".
#
# The harness itself never objects. A selection is a plain `model/selection`
# event on the target's own log, the agent reads it back on its next step, and
# the child's agent loop honours it -- so the whole refusal lives in the client
# bundle, and this patch lifts it there.
#
# 0.2.3-alpha.3 refactored the refusal into one helper and every site that
# used to spell the predicate out now reads it:
#
#   function modelSelectable(address){return address===void 0||address.mode===`continuable`}
#
# `address.mode` is the child's kind. A `continuable` child may be continued,
# and upstream now admits it to model selection; a `one-shot` child (and a
# child whose mode is still `unknown`) is still refused. So alpha.3 widened
# the predicate against alpha.2's `sessions.subagentAddress(sessionId)===void 0`,
# which refused EVERY addressed session -- continuable children included.
#
# The patch's intent is unchanged and upstream's widening does NOT satisfy it:
# under alpha.2 this patch made model selection available for EVERY session,
# and a sub-agent's session is the case the whole feature exists for. So the
# availability is lifted outright -- back to "every session may select" -- and
# upstream's widened admission is PRESERVED rather than reversed: unconditional
# availability admits everything upstream's predicate admitted, so a
# continuable child keeps working through upstream's own
# `subagents/selectModelByUser` host path, untouched.
#
# The consequence is recorded here rather than hidden: the client now also
# offers the selection for a one-shot child, and upstream's own host path
# refuses THAT case (`NOT_RESUMABLE` -- "has no supported continuation
# state"), so it is the host half (../host/subagent-model-selection.nix) that
# records the selection on such a child's own log.
#
# Three steps neutralise the refusal in the minified client bundle, and they
# cover the same three sites as under alpha.2:
#
#   * the two reads of the predicate that decide whether a session may select:
#     the /model command's own `available` closure, so the command is listed
#     for a sub-agent's session, and the composer's model seat, which reads
#     the same predicate as its `available` flag;
#   * the ModelDirectory's `assertAvailable()`, which refuses a load or a
#     submit before the selection is made;
#   * the two guards that threw "model selection is unavailable for addressed
#     subagent sessions" -- one in the option loader, one in the selection
#     handler.
#
# The needles are extended regular expressions because the bundle is minified:
# the same site is spelled without spaces upstream. Alpha.3 spells the
# predicate out at each of its call sites rather than in one place, so the
# first needle reaches TWO sites (the command's closure and the composer's
# seat) and the third reaches TWO sites as well (the option loader and the
# selection handler): both replace globally, and the second one replaces a
# single site.
#
# The helper's OWN body is deliberately not the needle. Its `||` cannot be
# written in a needle at all: `|` is the sed delimiter the wrapper uses, and
# `\|` is an alternation in GNU ERE rather than a literal pipe, so a needle
# that carries one would not match the text it claims to match. The call
# sites carry no pipe, so they are the sites this patch reaches -- and they
# are also the sturdier ones: they survive a change to the predicate's
# internals, which is the thing upstream keeps rewording. The helper's
# DEFINITION is left where it is, unused: a dead function in a minified
# bundle is inert, and removing it would need the very pipe the needle
# cannot carry.
#
# This patch targets the 0.2.3-alpha line and the 0.3.0-alpha line (alpha.3,
# alpha.4 and 0.3.0-alpha.1 spell the predicate and its call sites the same
# way, and all three were verified against it). Alpha.2 has no
# `modelSelectable` at all, so the needle finds nothing there and the wrapper
# reports "upstream changed it, nothing patched" instead of half-applying.
#
# The host half of the feature is ../host/subagent-model-selection.nix, and the
# child's model-switch notice is ../host/subagent-model-notice.nix.
{
  name = "subagent-model-selection";
  summary = "a sub-agent's own session accepts a model selection";
  steps = [
    {
      kind = "replace";
      global = true;
      target = "dsh-client-ui-model-selection/lib/client.js";
      needle = ''modelSelectable\(sessions\.subagentAddress\(sessionId\)\)'';
      replacement = "true";
      expect = [
        "const available=sessionId=>true;"
        "const available=true;"
      ];
    }
    {
      kind = "replace";
      target = "dsh-client-ui-model-selection/lib/client.js";
      needle = ''if\(!modelSelectable\(this\.address\(\)\)\)throw new Error\(`model selection is unavailable for addressed subagent sessions`\)'';
      replacement = "";
      expect = [
        "assertAvailable(){}"
      ];
    }
    {
      kind = "replace";
      global = true;
      target = "dsh-client-ui-model-selection/lib/client.js";
      needle = ''if\(!available\(session\.sessionId\)\)throw new Error\(`model selection is unavailable for addressed subagent sessions`\);'';
      replacement = "";
      expect = [
        "options:async session=>{return optionsOf("
        "onSelect:async(option,session)=>{const directory="
      ];
    }
  ];
}
