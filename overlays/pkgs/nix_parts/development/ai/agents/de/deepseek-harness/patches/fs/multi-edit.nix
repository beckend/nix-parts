# A workspace instruction file can name its documents by WILDCARD — this patch is its sibling
# on the tool surface: TWO primitives that let ONE invocation do many work units, shaped to
# the one event loop everything runs on.

# DSH runs on JS — one event loop. Handler code serializes on it, every dispatch pays
# settlement/logging/id-pair machinery, and every call burns one result block in model
# history. The answer is not more reliance on the model fanning out over the bounded rolling
# pool; it is tools that take MANY operations in ONE invocation. Two ship here:

#  1. multiedit — an ordered array of literal replacements applied to ONE file in a single
#     call: read the file once, apply each edit strictly against the result of the previous,
#     write once. Any failing edit aborts BEFORE any write, so a rejected call changes
#     nothing (the edit tool's unique-match / replace_all rules, enforced per edit with
#     index-labeled errors). Complements apply_patch rather than competing with it: textual
#     hunks with line context for structural changes, literal pairs for known strings.

#  2. read_many — several text files in one call, issue order preserved. Per-file failures
#     are reported individually (<path>/<error>) and never stop the others. Reuses the read
#     tool's own windowing and formatting helpers unchanged.

# Registration follows the package's existing idioms exactly: schema in the sibling-flag
# config style (multiEdit defaults from edit like applyPatch does; read_many rides read's
# caps), exclusive barrier for multiedit (no concurrency predicate — an editor is a barrier),
# isConcurrencySafe for read_many (readers opt in like the package's own read).
{
  name = "multi-edit";
  summary = "multiedit (atomic multi-edit, one write) and read_many (multi-file read, one call)";
  steps = [
    {
      kind = "diff";
      target = "dsh-tool-fs/lib/index.js";
      diff = ''
        --- a/lib/index.js
        +++ b/lib/index.js
        @@ -1492,6 +1492,156 @@
         * @param sandbox - the shared sandbox-escalation API (advertisement, mode stamping, denial mapping).
         * @param selection - the plugin's selection of each call's files.
         */
        +function applyMultiEditTool(ctx, sandbox, selection) {
        +	ctx.tools.register(defineTool({
        +		name: "multiedit",
        +		description: "Apply an ordered array of literal replacements to one UTF-8 text file in a single call.",
        +		parameters: {
        +			file_path: {
        +				type: "string",
        +				required: true,
        +				description: "Path to edit, resolved by the filesystem backend."
        +			},
        +			edits: {
        +				type: "array",
        +				required: true,
        +				description: "Edit operations applied sequentially; each operates on the result of the previous.",
        +				items: {
        +					type: "object",
        +					additionalProperties: false,
        +					properties: {
        +						old_string: {
        +							type: "string",
        +							required: true,
        +							description: "Literal text to replace; must appear exactly once unless replace_all is true."
        +						},
        +						new_string: {
        +							type: "string",
        +							required: true,
        +							description: "Literal replacement text. Use an empty string to delete the match."
        +						},
        +						replace_all: {
        +							type: "boolean",
        +							description: "Replace all matches of this edit. Defaults to false."
        +						}
        +					}
        +				}
        +			},
        +			...sandbox.escalationModes.length > 0 ? ESCALATION_SCHEMA_FIELDS.operation : {}
        +		},
        +		output: {
        +			schema: {
        +				type: "object",
        +				additionalProperties: false,
        +				properties: {
        +					path: {
        +						type: "string",
        +						required: true,
        +						description: "Canonical absolute path in the filesystem execution world."
        +					},
        +					before: {
        +						type: "string",
        +						required: true
        +					},
        +					after: {
        +						type: "string",
        +						required: true
        +					}
        +				}
        +			},
        +			render: (args, value) => [{
        +				type: "text",
        +				text: `Applied ''${args.edits.length} edit(s) to ''${value.path}.`
        +			}],
        +			presentationMeta: (_args, value) => ({
        +				path: value.path,
        +				diffs: computeHunkDiffs(value.path, value.before, value.after).map(({ path, oldText, newText }) => ({
        +					path,
        +					oldText,
        +					newText
        +				}))
        +			})
        +		},
        +		host: "bound",
        +		async execute(args, exec) {
        +			const input = parseMultiEditArgs(args);
        +			const policy = await sandbox.resolvePolicy("multiedit", args, exec);
        +			const files = await selection.files(exec);
        +			const target = await files.fs.resolve(input.filePath, files.resolveOptions);
        +			const content = await files.fs.readText(target, exec.signal);
        +			const updated = applyMultiEdits(content, input.edits, input.filePath);
        +			const outcome = await files.fs.writeText(target, updated, void 0, exec.signal, policy);
        +			const observed = mutationResult(ctx, files.fs, target, outcome, exec);
        +			return {
        +				path: observed.path,
        +				before: content,
        +				after: updated
        +			};
        +		},
        +		presentCall(args) {
        +			return {
        +				card: "diff",
        +				title: `Multi-edit ''${args.file_path}`,
        +				diffs: args.edits.map((edit) => ({
        +					path: args.file_path,
        +					oldText: edit.old_string || null,
        +					newText: edit.new_string
        +				})),
        +				locations: [{ path: args.file_path }]
        +			};
        +		},
        +		presentResult(_args, result) {
        +			if (result.isError) return void 0;
        +			const diffs = diffsFromMeta(result.meta);
        +			if (diffs === void 0) return void 0;
        +			return {
        +				card: "diff",
        +				title: "Multi-edit",
        +				diffs
        +			};
        +		}
        +	}));
        +}
        +/** Validate value constraints the schema DSL can't express, mirroring the edit tool's rules per edit. */
        +function parseMultiEditArgs(args) {
        +	if (args.file_path.trim().length === 0) throw new ToolArgsError(["file_path must be a non-empty string"]);
        +	if (!Array.isArray(args.edits) || args.edits.length === 0) throw new ToolArgsError(["edits must be a non-empty array"]);
        +	return {
        +		filePath: args.file_path,
        +		edits: args.edits.map((edit, index) => {
        +			if (typeof edit.old_string !== "string" || edit.old_string.length === 0) throw new ToolArgsError([`edits[''${index}].old_string must be a non-empty string`]);
        +			if (typeof edit.new_string !== "string") throw new ToolArgsError([`edits[''${index}].new_string must be a string`]);
        +			if (edit.old_string === edit.new_string) throw new ToolArgsError([`edits[''${index}]: old_string and new_string must differ`]);
        +			return {
        +				oldString: edit.old_string,
        +				newString: edit.new_string,
        +				replaceAll: edit.replace_all ?? false
        +			};
        +		})
        +	};
        +}
        +/**
        +* Apply edits sequentially against an evolving buffer with strict exact matching, mirroring the
        +* documented semantics of the single edit tool: replace_all false requires exactly one occurrence,
        +* true replaces every occurrence. Any failure aborts before any write, so a rejected call changes
        +* nothing.
        +* @param content - the current full text of the target file.
        +* @param edits - validated edits in application order.
        +* @param displayPath - shown in failure messages.
        +* @returns the updated content after every edit.
        +*/
        +function applyMultiEdits(content, edits, displayPath) {
        +	let buffer = content;
        +	for (let index = 0; index < edits.length; index += 1) {
        +		const edit = edits[index];
        +		const position = buffer.indexOf(edit.oldString);
        +		if (position === -1) throw new Error(`edits[''${index}] (''${displayPath}): old_string not found — re-read the file, then retry`);
        +		if (!edit.replaceAll && buffer.indexOf(edit.oldString, position + edit.oldString.length) !== -1) throw new Error(`edits[''${index}] (''${displayPath}): old_string matches multiple locations; add surrounding context to make it unique`);
        +		if (edit.replaceAll) buffer = buffer.split(edit.oldString).join(edit.newString);
        +		else buffer = buffer.slice(0, position) + edit.newString + buffer.slice(position + edit.oldString.length);
        +	}
        +	return buffer;
        +}
         function applyEditTool(ctx, sandbox, selection) {
         	ctx.tools.register(defineTool({
         		name: "edit",
        @@ -1857,6 +2007,85 @@
         *   `attachments`/`llm` services.
         * @param selection - the plugin's selection of each call's files.
         */
        +function applyReadManyTool(ctx, caps, selection) {
        +	ctx.tools.register(defineTool({
        +		name: "read_many",
        +		description: "Read multiple UTF-8 text files in one call and return their contents in issue order.",
        +		parameters: {
        +			file_paths: {
        +				type: "array",
        +				required: true,
        +				description: "Paths to read, resolved by the filesystem backend.",
        +				items: {
        +					type: "string"
        +				}
        +			},
        +			limit: {
        +				type: "number",
        +				description: `Maximum number of lines per file. Defaults to ''${caps.limit}.`
        +			}
        +		},
        +		output: {
        +			schema: {
        +				type: "object",
        +				additionalProperties: false,
        +				properties: {
        +					paths: {
        +						type: "array",
        +						required: true,
        +						items: {
        +							type: "string"
        +						}
        +					},
        +					sections: {
        +						type: "array",
        +						required: true,
        +						items: {
        +							type: "string"
        +						}
        +					}
        +				}
        +			},
        +			render: (_args, value) => [{
        +				type: "text",
        +				text: value.sections.join("\n")
        +			}],
        +			presentationMeta: (_args, value) => ({
        +				paths: value.paths
        +			})
        +		},
        +		isConcurrencySafe: () => true,
        +		host: "bound",
        +		async execute(args, exec) {
        +			if (!Array.isArray(args.file_paths) || args.file_paths.length === 0) throw new ToolArgsError(["file_paths must be a non-empty array"]);
        +			const files = await selection.files(exec);
        +			const sections = [];
        +			const paths = [];
        +			for (const filePath of args.file_paths) {
        +			try {
        +				const input = parseReadArgs({ file_path: filePath, ...args.limit === void 0 ? {} : { limit: args.limit } }, caps.limit);
        +				const { target, chunks } = await loadReadChunks(ctx, files, exec, filePath, caps.streamMinSize);
        +				const window = await buildWindow(chunks, {
        +					offset: input.offset,
        +					limit: input.limit,
        +					maxLineLength: caps.maxLineLength,
        +					maxBytes: caps.maxBytes
        +				}, target.displayPath);
        +				const outcome = { path: files.fs.processPath(target), ...window };
        +				paths.push(outcome.path);
        +				sections.push(formatReadOutput(outcome.path, outcome));
        +			} catch (error) {
        +				const message = error instanceof Error ? error.message : String(error);
        +				sections.push(`<path>''${filePath}</path>\n<error>''${message}</error>`);
        +			}
        +		}
        +		return {
        +			paths,
        +			sections
        +		};
        +	}
        +	}));
        +}
         function applyReadImageTool(ctx, selection) {
         	ctx.tools.register(defineTool({
         		name: "read_image",
        @@ -2214,6 +2443,7 @@
         	write: z.boolean().default(true),
         	edit: z.boolean().default(true),
         	applyPatch: z.boolean(),
        +	multiEdit: z.boolean(),
         	readLimit: z.number().default(READ_LIMIT),
         	readMaxLineLength: z.number().default(READ_MAX_LINE_LENGTH),
         	readMaxBytes: z.number().default(READ_MAX_BYTES),
        @@ -2223,7 +2453,8 @@
         function resolveConfig(config) {
         	return {
         		...config,
        -		applyPatch: config.applyPatch ?? config.edit
        +		applyPatch: config.applyPatch ?? config.edit,
        +		multiEdit: config.multiEdit ?? config.edit
         	};
         }
         /** Every read cap counts lines/chars/bytes — a positive integer, or windowing arithmetic misbehaves silently. */
        @@ -2244,6 +2475,12 @@
         		maxBytes: resolved.readMaxBytes,
         		streamMinSize: resolved.readStreamMinSize
         	}, selection);
        +	if (resolved.read) applyReadManyTool(ctx, {
        +		limit: resolved.readLimit,
        +		maxLineLength: resolved.readMaxLineLength,
        +		maxBytes: resolved.readMaxBytes,
        +		streamMinSize: resolved.readStreamMinSize
        +	}, selection);
         	if (resolved.readImage) ctx.inject(["attachments"], (imageCtx) => {
         		applyReadImageTool(imageCtx, selection);
         	});
        @@ -2252,6 +2489,7 @@
         		if (resolved.write) applyWriteTool(ctx, sandbox, resolved.edit, selection);
         		if (resolved.edit) applyEditTool(ctx, sandbox, selection);
         		if (resolved.applyPatch) applyApplyPatchTool(ctx, sandbox, selection);
        +		if (resolved.multiEdit) applyMultiEditTool(ctx, sandbox, selection);
         	}
         }
         //#endregion
      '';
      expect = [
        "multiEdit: config.multiEdit ?? config.edit"
        "name: \"multiedit\""
        "name: \"read_many\""
      ];
    }
  ];
}
