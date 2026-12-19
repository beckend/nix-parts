# Every request carries a temperature, and a route or a model may choose one.
#
# The harness used to send NO temperature at all: the field was omitted from
# every request, so each endpoint's own default decided. That is invisible --
# the transcript cannot say what was asked for, and two deployments of the same
# route can behave differently for no stated reason.
#
# Now the temperature is EXPLICIT, always:
#
#   * a route may declare one, and a model may declare one that overrides it;
#   * a request that names its own still wins;
#   * a request that names none sends the route's or the model's, and a route
#     that declares neither sends the harness's fallback of 1.0.
#
# The configuration lives in the provider catalog, beside the capacities it
# already declares:
#
#   providers:
#     zhipuai-coding-plan-custom:
#       temperature: 0.6
#       models:
#         - id: glm-5.4
#           temperature: 0.3
#
# The route's value is the default for the models under it; the model's own
# wins. The range is 0 to 2, the span the OpenAI-compatible endpoints accept;
# the Anthropic-compatible ones take 0 to 1.
#
# WHERE THE VALUE IS READ
#
# The catalog is the harness's own, and it already keeps one thing of exactly
# this shape: the per-request output caps a deployment chose, kept apart from
# the catalog's model capability (RouteCatalog.configuredMaxTokens). The
# temperature follows that precedent exactly -- a separate map of the values a
# deployment EXPLICITLY configured, keyed by model id, so that a route that
# names none records nothing and the fallback stays the fallback.
#
# The request is built in the adapter, where the model is already resolved, so
# the lookup is by the model the request actually names -- a model change
# cannot carry the old model's temperature over, because nothing about the
# temperature is stored in the request's own state.
#
# The caller's own temperature still wins: `options.temperature` is checked
# first, so a plugin that streams through ctx.llm with its own temperature
# keeps it. That includes the auto-review plugin, which asks for 0.
#
# The value is NOT recorded in the request header, and that is deliberate: the
# header is the deployment's own configuration, and a temperature the adapter
# supplies is not the deployment's -- it is the endpoint's effective sampling
# setting, which is the provider's answer rather than the harness's.
#
# WHAT THE ENDPOINT DOES WITH IT
#
# The harness now always NAMES a temperature; whether it reaches the wire is
# the protocol's rule, and pi-ai enforces it:
#
#   * openai-completions forwards it, always;
#   * anthropic-messages forwards it only when thinking is OFF, because
#     Anthropic's API refuses a temperature beside extended thinking (and
#     Claude Opus 4.7+ refuses any non-default value).
#
# So on an anthropic-messages route that runs with reasoning on, the harness
# names the temperature and pi-ai drops it -- the endpoint's own default
# applies, and no configuration here can change that. That is the endpoint's
# rule, not a gap in this patch: the value is resolved and handed over, and
# the protocol decides whether it may be used.
{
  name = "temperature";
  summary = "a route or a model may choose the temperature; every request sends one, defaulting to 1.0";
  steps = [
    {
      kind = "diff";
      target = "dsh-llm-pi-ai/lib/index.js";
      diff = ''
        --- a/lib/index.js
        +++ b/lib/index.js
        @@ -719,6 +719,7 @@
         	assertOfferedCompatFields(provider, "route", request.compat);
         	const seen = /* @__PURE__ */ new Set();
         	const configuredMaxTokens = /* @__PURE__ */ new Map();
        +	const configuredTemperatures = /* @__PURE__ */ new Map();
         	const resolveEntry = (entry) => {
         		assertOfferedCompatFields(provider, `model "''${entry.id}"`, entry.compat);
         		if (entry.id.length === 0) invalid(provider, "has a model with an empty id");
        @@ -734,6 +735,10 @@
         		const maxTokens = entry.maxTokens ?? base?.maxTokens ?? request.defaultMaxTokens;
         		if (!Number.isInteger(maxTokens) || maxTokens <= 0) invalid(provider, `model "''${entry.id}" maxTokens must be a positive integer`);
         		if (entry.maxTokens !== void 0) configuredMaxTokens.set(entry.id, entry.maxTokens);
        +		// The model's own temperature wins over the route's, and only an explicit
        +		// one is a deployment choice: a route that names neither records nothing.
        +		const temperature = entry.temperature ?? request.temperature;
        +		if (temperature !== void 0) configuredTemperatures.set(entry.id, temperature);
         		return {
         			...base,
         			id: entry.id,
        @@ -770,6 +775,7 @@
         	return {
         		models: serviceableModels,
         		configuredMaxTokens,
        +		configuredTemperatures,
         		modelErrors
         	};
         }
        @@ -1076,7 +1082,8 @@
         	maxTokens: z.number().step(1).min(1),
         	input: z.array(z.union(MODALITIES)),
         	reasoningEfforts: z.union([z.const(false), reasoningEfforts]),
        -	compat: compatProfile
        +	compat: compatProfile,
        +	temperature: z.number().min(0).max(2)
         };
         const modelProfile = z.object({
         	id: z.string().required(),
        @@ -1094,6 +1101,7 @@
         	compat: compatProfile,
         	defaultContextWindow: z.number().step(1).min(1).default(DEFAULT_CONTEXT_WINDOW),
         	defaultMaxTokens: z.number().step(1).min(1).default(DEFAULT_MAX_TOKENS),
        +	temperature: z.number().min(0).max(2),
         	defaultInput: z.array(z.union(MODALITIES)).default([...DEFAULT_INPUT]),
         	headers: z.dict(z.string()),
         	reasoning: z.union(THINKING_LEVELS),
        @@ -1207,7 +1215,8 @@
         				...source.compat === void 0 ? {} : { compat: source.compat },
         				defaultInput,
         				defaultContextWindow: source.defaultContextWindow ?? 1e6,
        -				defaultMaxTokens: source.defaultMaxTokens ?? 128e3
        +				defaultMaxTokens: source.defaultMaxTokens ?? 128e3,
        +				...source.temperature === void 0 ? {} : { temperature: source.temperature }
         			}, validation);
         			catalogError = catalog.modelErrors.values().next().value;
         			piProvider = buildProvider({
        @@ -1239,6 +1248,7 @@
         			...rest.headers === void 0 ? {} : { headers: { ...rest.headers } },
         			...rest.thinkingBudgets === void 0 ? {} : { thinkingBudgets: { ...rest.thinkingBudgets } },
         			configuredMaxTokens: catalog?.configuredMaxTokens ?? /* @__PURE__ */ new Map(),
        +			configuredTemperatures: catalog?.configuredTemperatures ?? /* @__PURE__ */ new Map(),
         			modelErrors: catalog?.modelErrors ?? /* @__PURE__ */ new Map(),
         			...piProvider === void 0 ? {} : { piProvider },
         			...catalogError === void 0 ? {} : { catalogError }
        @@ -2290,7 +2300,9 @@
         					onResponse: (response) => {
         						lastResponse = response;
         					},
        -					...options.temperature === void 0 ? {} : { temperature: options.temperature },
        +					// The temperature this request carries: the caller's own, else the one the
        +					// route or model configured, else the harness's fallback of 1.0.
        +					temperature: options.temperature ?? profile.configuredTemperatures.get(model.id) ?? 1.0,
         					...options.maxTokens === void 0 ? {} : { maxTokens: options.maxTokens },
         					...options.sessionId === void 0 ? {} : { sessionId: String(options.sessionId) },
         					signal: watchdog.signal,
      '';
      expect = [
        "temperature: z.number().min(0).max(2)"
        "const configuredTemperatures = /* @__PURE__ */ new Map();"
        "temperature: options.temperature ?? profile.configuredTemperatures.get(model.id) ?? 1.0,"
      ];
    }
  ];
}
