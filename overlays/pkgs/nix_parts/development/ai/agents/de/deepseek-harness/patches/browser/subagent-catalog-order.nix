# Renders the subagent catalog NEWEST first. Upstream lists a parent's direct
# children in catalog event order -- creation order -- so the dropdown tree
# opens with the OLDEST child on top (dsh-subagent: subagentCatalogEntries
# walks the chunked list head in append order, dsh-client-ui-subagent renders
# that array verbatim). On a parent with hundreds of children the newest entry
# -- the one just spawned, usually the one still running -- sits behind a
# scroll to the very bottom, which is the entry the operator wants one hover
# away. The sort is applied where the projection array becomes render state
# -- the `catalogs` memo in the dsh-client-ui-subagent bundle -- so it covers
# the root dropdown and every expanded descendant level from a single site,
# and it stays display-only: the durable subagentCatalog projection and every
# other consumer of it keep upstream's event order. Descending `createdAt` is
# the display order; ES2019+ `sort` is stable, so equal timestamps keep their
# catalog event order.
#
# The needle is an ERE, because `(projected ??)` holds regex metacharacters,
# and it tolerates every shape the same site takes: the rc line ships the
# client UI bundles minified (`entries:(projected??[]).map(entry=>({`) where
# the alpha line shipped them readable (`entries: (projected ?? []).map((entry)
# => ({`), so the minifier dropped both the spaces and the arrow parameter's
# redundant parens, and a spacing-exact needle matched neither spelling
# after the re-minification.
#
# The bundle is MINIFIED: the site sits inside a single 58 KB line, so a
# unified diff of it would be a 116 KB file of noise that no reviewer can
# read, and it would break on the next re-minification upstream. The needle
# is a pattern instead, matched by its identifiers.
{
  name = "subagent-catalog-order";
  summary = "the subagent dropdown lists the newest child first";
  steps = [
    {
      kind = "replace";
      target = "dsh-client-ui-subagent/lib/client.js";
      needle = ''entries:[[:space:]]*\(projected[[:space:]]*\?\?[[:space:]]*\[\]\)\.map\((\()?entry(\))?[[:space:]]*=>[[:space:]]*\(\{'';
      replacement = "entries: (projected ?? []).slice().sort((a, b) => (b.createdAt ?? 0) - (a.createdAt ?? 0)).map((entry) => ({";
      expect = [ ".slice().sort((a, b) => (b.createdAt ?? 0) - (a.createdAt ?? 0))" ];
    }
  ];
}
