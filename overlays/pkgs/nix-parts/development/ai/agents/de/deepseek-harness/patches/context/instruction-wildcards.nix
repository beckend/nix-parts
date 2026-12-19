# A workspace instruction file can name its documents by WILDCARD, and the
# harness expands the reference into the document.
#
# THE PROBLEM
#
# `CLAUDE.md` is 879 bytes, and ten of its tokens are references to the
# documentation that actually describes the tools: 4,751 bytes of Forgejo
# reference, 5,986 bytes of Rust-docs reference, 25,016 bytes of
# rust-mcp-filesystem reference. The harness delivered those 879 bytes. The
# 35,753 bytes behind the tokens never reached the model, so the model had a
# heading, a path, and nothing else -- in every session, and in every
# sub-agent.
#
# The file states the intent itself: "These mirror the `instructions` globs from
# `opencode.jsonc`." It was written for a product that resolves those
# references. The harness does not, and upstream says so itself:
# "`@path` imports are not interpreted"
# (packages/context/agent-instructions/README.md:223).
#
# THE MECHANISM
#
# The harness gains the CAPABILITY, expressed in the file that owns the content:
#
#   @documentations/AI/tools/forgejo/**/*.md
#
# is replaced by the content of every file it names, one section each, in the
# harness's own `Instructions from: <path>` frame -- the frame the model has
# already seen for `AGENTS.md` and `CLAUDE.md`. No new vocabulary, no new
# context kind, no configuration key: the pattern lives in the instruction
# file, next to the heading it documents, and travels with the repository.
#
# THE SEAM: `readBounded`
#
# `readBounded` is the ONE function that reads instruction content, and it has
# exactly TWO callers: the baseline load (`loadBaselineInstructionSet`) and the
# reconciliation path (`readScopeInstruction`). Everything downstream is
# inherited unchanged: the byte budget measures the rendered text, so the
# expanded content is budgeted like any other instruction text; the digest is
# taken over the content `readScopeInstruction` returns, which is now the
# expanded content, so the change detection sees the expanded text; the
# rendering frame and its escaping are upstream's.
#
# The narrower candidate was rejected for a reason worth recording:
# `readScopeInstruction` SOUNDS like the right place -- it is the thing the
# reconciliation loop calls -- but it has ONE caller, and the baseline load
# never goes through it. Patching only that would have expanded the REFRESH
# messages while the session's FIRST message kept its literal `@` tokens. The
# rule: patch the function BOTH paths call, not the function whose name sounds
# right.
#
# THE TOKEN GRAMMAR
#
# The token is `@` + a path, preceded by whitespace or an open parenthesis.
# `foo@bar.com` is not a token, because the `@` does not start one. Two forms,
# one grammar: the plain path (exactly one file) and the wildcard (Node's glob:
# `*`, `**`, `?`, `[...]`, `{a,b}`). A token that carries any of `* ? [ ] { }`
# takes the wildcard branch.
#
# Every token is resolved against TWO bases -- the including file's own
# directory first, then the project root (the nearest ancestor holding a `.git`
# entry) when that is a different directory. The matches from both are merged,
# deduplicated by absolute path and sorted, so the rendered order is
# reproducible.
#
# A TOKEN THAT NAMES NOTHING STAYS LITERAL, and the session still loads.
#
# THE EXPANSION ADDS NO BOUND OF ITS OWN
#
# The plan this patch implements put four caps on the expansion: a per-file cap
# of 65,536 bytes, a running per-file-total budget of 131,072, a nesting depth
# of 3, and 64 matched files per token. They are gone, and the per-file one
# was not merely unwanted -- it was WRONG. It was 65,536 bytes for an imported
# document, while the harness's own limit for an instruction FILE is
# `maxSourceBytes` -- 1,048,576. The patch skipped documents upstream would
# have loaded, and imported ones are instruction files by intent.
#
# The bounds that exist are the harness's own: `maxSourceBytes` for a source
# file, and `maxBytes` for a rendered chain -- which is the operator's to
# raise, and which trims what the MODEL sees rather than what the expansion may
# read.
#
# What the region must still guarantee is that it TERMINATES, and the shared
# `seen` set is what guarantees that: a file is marked before its content is
# expanded, so a self-referential import (`@CLAUDE.md` inside `CLAUDE.md`)
# resolves once and then leaves the repeat literal. That is not a cap -- it is
# correctness.
#
# WHAT THIS DOES NOT DO
#
# It does not change the authority model: an imported document is still
# workspace text, still user-role, still inside the `<system-reminder>` frame
# the plugin owns, and still subject to the same chain budget.
#
# It does not promise freshness: an imported file's edit is picked up when the
# PARENT instruction file is re-read, because the plugin's cache keys on the
# parent's own provider version. The wildcard widens that surface -- one token
# now names ten files -- but the law is the same one opencode has for nested
# instruction files.
#
# It reads imported documents with `node:fs`, not through the `ctx.fs`
# provider, so the expansion is not subject to the provider's sandbox and
# permission policy the way the instruction file itself is. The reason is that
# the expansion happens inside a bundle patch, where the provider is not in
# scope; the alternative is a plugin, which is what this repository ruled out.
#
# THE REBASE ONTO 0.3.0-alpha.1
#
# 0.3.0-alpha.1 rewrote the bundle's import block: the named `node:path`
# import no longer carries `basename` and `sep`, and the `dsh-home-paths`
# import gained the directory-name constants. The old diff's first hunk
# matched that import block, so the whole diff was refused -- "does not
# apply; upstream changed it, nothing patched" -- and none of the three
# hunks ran, because a diff applies as a unit.
#
# The region itself needed ONE adaptation: the separator comes from the
# namespace import (`nodePath.sep`), which the file already carries and
# already uses, so the named import does not have to grow `sep` back. Every
# other line of the region is unchanged, and the seam is where it was:
# `readBounded` still reads the stream into `parts` and joins it, and the
# expansion is still the last thing that happens to the joined text.
{
  name = "instruction-wildcards";
  summary = "a workspace instruction file can name its documents by wildcard, and the harness expands them";
  steps = [
    {
      kind = "diff";
      target = "dsh-agent-instructions/lib/index.js";
      diff = ''
        --- a/lib/index.js
        +++ b/lib/index.js
        @@ -4,7 +4,7 @@
         import { createUserMessage } from "@deepseek-ai/dsh-llm";
         import z from "@deepseek-ai/schemastery";
         import { AGENTS_HOME_DIR_NAME, AGENTS_HOME_ENV, DEFAULT_AGENTS_HOME_DISPLAY, DEFAULT_DSH_HOME_DISPLAY, DSH_HOME_DIR_NAME, DSH_HOME_ENV, agentsHomeDisplay, dshHomeDisplay, resolveAgentsHome, resolveDshHome } from "@deepseek-ai/dsh-home-paths";
        -import { createReadStream } from "node:fs";
        +import { createReadStream, existsSync, globSync, readFileSync, statSync } from "node:fs";
         import { stat } from "node:fs/promises";
         import { assertNever } from "@deepseek-ai/dsh-util-values";
         import { createHash } from "node:crypto";
        @@ -870,6 +870,83 @@
         	});
         	for await (const chunk of stream) yield String(chunk);
         }
        +//#region instruction imports
        +/**
        +* Expand `@path` references inside a loaded instruction file.
        +*
        +* A token that names an existing file is replaced by that file's content; a token
        +* that carries a glob pattern is replaced by the content of every file it
        +* matches, so an instruction file can compose other documents the way the Claude
        +* Code import convention does. A token that names nothing is left exactly as it
        +* was.
        +*
        +* The expansion adds no bound of its own. The bounds that exist are the
        +* harness's own: `maxSourceBytes` for a source file and `maxBytes` for a
        +* rendered chain. The only thing this region must guarantee is that it
        +* TERMINATES, and the shared `seen` set is what guarantees that.
        +*/
        +const INSTRUCTION_IMPORT_PATTERN = /(^|[\s(])@(?:"([^"\n]+)"|([^\s`)\]}]+))/g;
        +const INSTRUCTION_IMPORT_GLOB_CHARS = /[*?\[\]{}]/;
        +function findInstructionProjectRoot(startDir) {
        +	let dir = startDir;
        +	for (;;) {
        +		if (existsSync(join(dir, ".git"))) return dir;
        +		const parent = dirname(dir);
        +		if (parent === dir) return void 0;
        +		dir = parent;
        +	}
        +}
        +function readInstructionImport(absolutePath) {
        +	try {
        +		if (!statSync(absolutePath).isFile()) return void 0;
        +		return readFileSync(absolutePath, "utf8");
        +	} catch {
        +		return void 0;
        +	}
        +}
        +function globInstructionImports(pattern) {
        +	try {
        +		return globSync(pattern, { exclude: (entry) => String(entry).includes("node_modules") }).map((match) => resolve(match));
        +	} catch {
        +		return [];
        +	}
        +}
        +function resolveInstructionImports(baseDir, token) {
        +	if (token === "" || token.includes("\n")) return [];
        +	const root = findInstructionProjectRoot(baseDir);
        +	const bases = [baseDir];
        +	if (root !== void 0 && root !== baseDir) bases.push(root);
        +	const found = new Set();
        +	for (const base of bases) {
        +		const pattern = isAbsolute(token) ? token : resolve(base, token);
        +		const matches = INSTRUCTION_IMPORT_GLOB_CHARS.test(token) ? globInstructionImports(pattern) : existsSync(pattern) ? [pattern] : [];
        +		for (const match of matches) found.add(match);
        +	}
        +	return [...found].sort();
        +}
        +function expandInstructionImports(content, absolutePath, seen = new Set()) {
        +	const baseDir = dirname(absolutePath);
        +	return content.replace(INSTRUCTION_IMPORT_PATTERN, (match, lead, quoted, bare) => {
        +		const token = quoted ?? bare;
        +		if (token === void 0) return match;
        +		const resolved = resolveInstructionImports(baseDir, token);
        +		if (resolved.length === 0) return match;
        +		const sections = [];
        +		for (const path of resolved) {
        +			if (seen.has(path)) continue;
        +			const imported = readInstructionImport(path);
        +			if (imported === void 0) continue;
        +			seen.add(path);
        +			const nested = expandInstructionImports(imported, path, seen);
        +			const root = findInstructionProjectRoot(baseDir);
        +			const display = root !== void 0 && path.startsWith(root + nodePath.sep) ? relative(root, path) : relative(baseDir, path);
        +			sections.push(`Instructions from: ''${display}\n\n''${nested}`);
        +		}
        +		if (sections.length === 0) return match;
        +		return `''${lead}''${sections.join("\n\n")}`;
        +	});
        +}
        +//#endregion
         async function readBounded(file, maxSourceBytes, fileSystem, signal) {
         	signal?.throwIfAborted();
         	if (file.size !== void 0 && file.size > maxSourceBytes) return void 0;
        @@ -884,7 +961,7 @@
         			parts.push(chunk);
         		}
         		signal?.throwIfAborted();
        -		return parts.join("");
        +		return expandInstructionImports(parts.join(""), file.absolutePath);
         	} catch {
         		signal?.throwIfAborted();
         		return;
      '';
      expect = [
        "import { createReadStream, existsSync, globSync, readFileSync, statSync } from \"node:fs\";"
        "function expandInstructionImports(content, absolutePath, seen = new Set()) {"
        "return expandInstructionImports(parts.join(\"\"), file.absolutePath);"
      ];
    }
  ];
}
