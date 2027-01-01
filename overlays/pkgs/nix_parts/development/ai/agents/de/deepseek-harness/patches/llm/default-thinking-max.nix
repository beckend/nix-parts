# Every model picked by default starts its thinking at the highest level the
# model offers.
#
# The effort a selection runs at when nobody named one is not one constant:
# it is the `reasoning.defaultEffort` field that
# `LlmRuntime.normalizeModelInfo` attaches to every exact model's metadata
# (dsh-llm/lib/index.js). That one datum fans out to every surface that
# decides a default:
#
#   * the browser model catalog (dsh-api-settings-controller's
#     buildModelCatalog copies `resolved.reasoning.defaultEffort`), so the
#     composer's model seat and the /model popup send the model's default
#     effort with every pick and show it as the active level;
#   * dsh-api-settings-controller initializeDefaultModel saves a first
#     default model with `model.reasoning.defaultEffort`;
#   * resolveCallWithInfo materializes the config for every request that
#     names no effort: `effective = requested ?? reasoning.defaultEffort`,
#     so a session whose selection carries no effort (a default from the
#     profile, an old header, a sub-agent) runs at it.
#
# Upstream leaves defaultEffort to the adapter: dsh-llm-deepseek defaults it
# to `high` (or the provider config's reasoningEffort, or `off` when
# thinking is disabled), and dsh-llm-pi-ai derives it from the profile or
# leaves it unset (the UI then offers a "provider default" choice). So a
# picked model starts at `high`, or at whatever the endpoint picks, not at
# the top of its own ladder.
#
# This patch makes normalizeModelInfo set `defaultEffort` to the LAST effort
# in the adapter's own list. Both adapters list efforts in escalation order
# (`off < minimal < low < medium < high < xhigh < max` for dsh-llm-pi-ai's
# THINKING_LEVELS; `off < low < high < max` for dsh-llm-deepseek's
# REASONING_EFFORTS), so the last is the highest/longest thinking level the
# model supports -- `max` where offered, else `xhigh`, else `high`, ...
#
# What is NOT changed:
#
#   * An explicit effort still wins. resolveCallWithInfo keeps
#     `requested ?? reasoning.defaultEffort`, so a selection that names a
#     level (a /model pick of a level, a plugin's choice, a saved selection
#     with reasoningEffort) runs at that level.
#   * The adapter's validation is kept: an adapter returning an unknown
#     defaultEffort still throws INVALID_MODEL_REASONING before the override.
#   * A model with thinking disabled keeps its single `off` effort (last is
#     first), so a disabled-thinking provider is not turned back on.
#
# The change is made in the ONE normalizer every adapter's exact model
# metadata passes through. It ships in six copies: the bundled entry point
# and the tsc-built types tree of dsh-llm, and a vendored copy of the library
# inside dsh-tmux-context, dsh-repeat-tool-reminder and the two
# session-persistence worker bundles. Every copy is listed below; the closing
# step checks that no copy was left at upstream's expression, so a copy that
# appears in a later release is reported rather than silently missed.
{
  name = "default-thinking-max";
  summary = "picked models default to the highest reasoning effort";
  steps = [
    {
      kind = "diff";
      target = "dsh-llm/lib/index.js";
      diff = ''
        --- a/lib/index.js
        +++ b/lib/index.js
        @@ -2313,7 +2313,7 @@
         				...info,
         				reasoning: {
         					efforts,
        -					...reasoning.defaultEffort === void 0 ? {} : { defaultEffort: reasoning.defaultEffort }
        +					defaultEffort: efforts[efforts.length - 1].id
         				}
         			};
         		}
      '';
      expect = [
        "defaultEffort: efforts[efforts.length - 1].id"
      ];
    }
    {
      kind = "diff";
      target = "dsh-llm/lib/types/index.js";
      diff = ''
        --- a/lib/types/index.js
        +++ b/lib/types/index.js
        @@ -684,7 +684,7 @@
                         ...info,
                         reasoning: {
                             efforts,
        -                    ...reasoning.defaultEffort === undefined ? {} : { defaultEffort: reasoning.defaultEffort },
        +                    defaultEffort: efforts[efforts.length - 1].id,
                         },
                     };
                 }
      '';
      expect = [
        "defaultEffort: efforts[efforts.length - 1].id"
      ];
    }
    {
      kind = "diff";
      target = "dsh-tmux-context/lib/index.js";
      diff = ''
        --- a/lib/index.js
        +++ b/lib/index.js
        @@ -2053,7 +2053,7 @@
         				...info,
         				reasoning: {
         					efforts,
        -					...reasoning.defaultEffort === void 0 ? {} : { defaultEffort: reasoning.defaultEffort }
        +					defaultEffort: efforts[efforts.length - 1].id
         				}
         			};
         		}
      '';
      expect = [
        "defaultEffort: efforts[efforts.length - 1].id"
      ];
    }
    {
      kind = "diff";
      target = "dsh-repeat-tool-reminder/lib/index.js";
      diff = ''
        --- a/lib/index.js
        +++ b/lib/index.js
        @@ -2052,7 +2052,7 @@
         				...info,
         				reasoning: {
         					efforts,
        -					...reasoning.defaultEffort === void 0 ? {} : { defaultEffort: reasoning.defaultEffort }
        +					defaultEffort: efforts[efforts.length - 1].id
         				}
         			};
         		}
      '';
      expect = [
        "defaultEffort: efforts[efforts.length - 1].id"
      ];
    }
    {
      kind = "diff";
      target = "dsh-session-persistence-jsonl/lib/worker.cjs";
      diff = ''
        --- a/lib/worker.cjs
        +++ b/lib/worker.cjs
        @@ -6708,7 +6708,7 @@
         				...info,
         				reasoning: {
         					efforts,
        -					...reasoning.defaultEffort === void 0 ? {} : { defaultEffort: reasoning.defaultEffort }
        +					defaultEffort: efforts[efforts.length - 1].id
         				}
         			};
         		}
      '';
      expect = [
        "defaultEffort: efforts[efforts.length - 1].id"
      ];
    }
    {
      kind = "diff";
      target = "dsh-session-persistence-sqlite/lib/worker.cjs";
      diff = ''
        --- a/lib/worker.cjs
        +++ b/lib/worker.cjs
        @@ -5071,7 +5071,7 @@
         				...info,
         				reasoning: {
         					efforts,
        -					...reasoning.defaultEffort === void 0 ? {} : { defaultEffort: reasoning.defaultEffort }
        +					defaultEffort: efforts[efforts.length - 1].id
         				}
         			};
         		}
      '';
      expect = [
        "defaultEffort: efforts[efforts.length - 1].id"
      ];
    }
    {
      kind = "verify";
      absent = [ "defaultEffort: reasoning.defaultEffort" ];
    }
  ];
}
