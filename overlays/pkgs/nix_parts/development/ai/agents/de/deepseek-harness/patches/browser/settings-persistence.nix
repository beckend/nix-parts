# The Models settings page fails with "settings are unavailable in this
# browser" on any non-loopback origin. Upstream decides Host settings
# persistence from the page's own hostname (dsh-client-connection:
# `isLoopback` is `localhost`, `[::1]`, or `127/8` only), and this LAN name
# matches none of them, so the client never builds a document controller --
# leaving the mirror with no view and no error, which the page then renders
# under its generic "Loading the provider directory failed" heading. Nothing
# failed; the read was never attempted.
#
# The ternary in dsh-client-ui-settings-general is dropped so the controller
# is built unconditionally. Patching that one site rather than widening
# `isLoopbackHostname` keeps the /api Host trust fence (the DNS-rebinding
# defense on an API where `session.prompt` runs bash) exactly as upstream
# ships it; that predicate is shared with the fence, so teaching it about
# `.lan` would have widened the fence too.
#
# The site moved at least once already: through 0.2.1-alpha.3 upstream ended
# the ternary with `: "memory"` in the older dsh-client-ui-settings bundle,
# so this patch matched nothing from that version on and only its stderr
# warning said so. Both the package and the false arm are retargeted here;
# expect the next release to break it again the same way, and treat the
# warning as a real failure.
#
# It also changed SHAPE in the rc line, without moving: 0.2.2-rc.5 ships the
# client UI bundles minified, where the alpha line shipped them readable --
# the same ternary, but written
# `ctx.remote.$host.isLoopback?new SettingsDocumentStore(ctx,ctx.configForms.describe()):void 0`
# instead of with spaces around the operators. The needle is therefore
# matched by its identifiers and tolerates any spacing, so a re-minified
# bundle is still patched.
#
# This makes settings writable from the LAN origin as well as readable. That
# is upstream's loopback-page trust extended to a trusted LAN; do not widen
# the reach of this deployment without re-reading that trade.
#
# The bundle is MINIFIED: the ternary sits inside a single 9.5 KB line, so a
# unified diff of it would be a 19 KB file of noise that no reviewer can
# read, and it would break on the next re-minification upstream. The needle
# is a pattern instead, matched by its identifiers.
{
  name = "settings-persistence";
  summary = "the settings document controller is built on any origin";
  steps = [
    {
      kind = "replace";
      target = "dsh-client-ui-settings-general/lib/client.js";
      needle = ''ctx\.remote\.[$]host\.isLoopback[[:space:]]*\?[[:space:]]*new[[:space:]]+SettingsDocumentStore\(ctx,[[:space:]]*ctx\.configForms\.describe\(\)\)[[:space:]]*:[[:space:]]*void[[:space:]]+0'';
      replacement = "new SettingsDocumentStore(ctx, ctx.configForms.describe())";
      expect = [ "new SettingsDocumentStore(ctx, ctx.configForms.describe())" ];
    }
  ];
}
