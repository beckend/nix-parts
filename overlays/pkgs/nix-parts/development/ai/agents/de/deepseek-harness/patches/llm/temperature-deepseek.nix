# The DeepSeek Messages route may choose a temperature, and every request on
# it sends one.
#
# The pi-ai half of this feature is ../llm/temperature.nix; this is the other
# adapter, and it works the same way:
#
#   * a route may declare a temperature, and a model may declare one that
#     overrides it;
#   * a request that names its own still wins;
#   * a request that names none sends the model's or the route's, and a route
#     that declares neither sends the harness's fallback of 1.0.
#
# The bounds are re-judged where the schema is bypassed. The catalog can be
# built programmatically -- by the account and api-key plugins that spread
# these same fields into their own routes -- and a schema that is not the only
# door is not a bound. The DeepSeek adapter already re-judges maxTokens the
# same way, and the temperature follows it exactly.
#
# The range is 0 to 2, the span the OpenAI-compatible endpoints accept; the
# Anthropic-compatible ones take 0 to 1.
{
  name = "temperature-deepseek";
  summary = "the DeepSeek Messages route may choose the temperature; every request sends one, defaulting to 1.0";
  steps = [
    {
      kind = "diff";
      target = "dsh-llm-deepseek/lib/index.js";
      diff = ''
        --- a/lib/index.js
        +++ b/lib/index.js
        @@ -311,6 +311,7 @@
         	description: z.string(),
         	contextWindow: z.number().step(1).min(1),
         	maxTokens: z.number().step(1).min(1),
        +	temperature: z.number().min(0).max(2),
         	imagePixelBudget: z.union([z.number().step(1).min(1), "low"]),
         	imageTargetBytes: z.number().step(1).min(1).max(MAX_IMAGE_BYTES),
         	systemPromptUpdate: z.const("in-history"),
        @@ -332,6 +333,7 @@
         		"max"
         	]).volatile(),
         	maxTokens: z.number().step(1).min(1).max(Number.MAX_SAFE_INTEGER).default(DEFAULT_MAX_TOKENS).volatile(),
        +	temperature: z.number().min(0).max(2).volatile(),
         	defaultContextWindow: z.number().step(1).min(1).default(DEFAULT_CONTEXT_WINDOW).volatile(),
         	models: z.array(catalogModel).default(DEFAULT_MODELS).volatile(),
         	streamIdleTimeoutMs: z.number().min(Number.MIN_VALUE).max(MAX_TIMER_DELAY_MS).default(DEFAULT_STREAM_IDLE_TIMEOUT_MS).volatile(),
        @@ -373,6 +375,7 @@
         		if (model.name !== void 0 && model.name.length === 0) throw new Error(`llm-deepseek: catalog model "''${model.id}" has an empty name`);
         		if (model.contextWindow !== void 0 && (!Number.isInteger(model.contextWindow) || model.contextWindow <= 0)) throw new Error(`llm-deepseek: catalog model "''${model.id}" contextWindow must be a positive integer`);
         		if (model.maxTokens !== void 0 && (!Number.isInteger(model.maxTokens) || model.maxTokens <= 0)) throw new Error(`llm-deepseek: catalog model "''${model.id}" maxTokens must be a positive integer`);
        +		if (model.temperature !== void 0 && (!Number.isFinite(model.temperature) || model.temperature < 0 || model.temperature > 2)) throw new Error(`llm-deepseek: catalog model "''${model.id}" temperature must be a number between 0 and 2`);
         		const inputModalities = model.inputModalities ?? ["text"];
         		if (inputModalities.length === 0) throw new Error(`llm-deepseek: catalog model "''${model.id}" inputModalities must not be empty`);
         		if (inputModalities.some((modality) => !MODEL_MODALITIES.includes(modality))) throw new Error(`llm-deepseek: catalog model "''${model.id}" inputModalities must contain only "text" and "image"`);
        @@ -394,6 +397,7 @@
         			...model.description === void 0 ? {} : { description: model.description },
         			...model.contextWindow === void 0 ? {} : { contextWindow: model.contextWindow },
         			...model.maxTokens === void 0 ? {} : { maxTokens: model.maxTokens },
        +			...model.temperature === void 0 ? {} : { temperature: model.temperature },
         			...model.systemPromptUpdate === void 0 ? {} : { systemPromptUpdate: model.systemPromptUpdate },
         			...model.toolUpdate === void 0 ? {} : { toolUpdate: model.toolUpdate },
         			inputModalities: [...inputModalities],
        @@ -456,6 +460,7 @@
         	const baseURL = config.baseURL ?? environment?.get(BASE_URL_ENV)?.value ?? "https://api.deepseek.com/anthropic";
         	const parsed = new URL(baseURL);
         	if (!["http:", "https:"].includes(parsed.protocol) || parsed.username || parsed.password || parsed.search || parsed.hash) throw new Error("llm-deepseek: Messages baseURL must be an HTTP(S) root without credentials, query, or fragment");
        +	if (config.temperature !== void 0 && (!Number.isFinite(config.temperature) || config.temperature < 0 || config.temperature > 2)) throw new Error("llm-deepseek: temperature must be a number between 0 and 2");
         	return {
         		baseURL,
         		defaults: {
        @@ -463,6 +468,7 @@
         			reasoningEffort: config.reasoningEffort
         		},
         		maxTokens: config.maxTokens ?? 256e3,
        +		temperature: config.temperature,
         		defaultContextWindow: config.defaultContextWindow ?? 1e6,
         		models: resolveModels(config.models),
         		streamIdleTimeoutMs,
        @@ -1891,7 +1897,9 @@
         		thinking: { type: effort === "off" ? "disabled" : "enabled" },
         		...effort === "off" ? {} : { output_config: { effort } },
         		...system.length === 0 ? {} : { system },
        -		...options.temperature === void 0 ? {} : { temperature: options.temperature },
        +		// The temperature this request carries: the caller's own, else the model's,
        +		// else the route's, else the harness's fallback of 1.0.
        +		temperature: options.temperature ?? model?.temperature ?? connection.temperature ?? 1.0,
         		...options.stop === void 0 ? {} : { stop_sequences: options.stop },
         		...options.tools === void 0 ? {} : { tools: options.tools.map((tool) => ({
         			name: tool.name,
      '';
      expect = [
        "temperature: z.number().min(0).max(2),"
        "temperature: z.number().min(0).max(2).volatile(),"
        "temperature: options.temperature ?? model?.temperature ?? connection.temperature ?? 1.0,"
      ];
    }
  ];
}
