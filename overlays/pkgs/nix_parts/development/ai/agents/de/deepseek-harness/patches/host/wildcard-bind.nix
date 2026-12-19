# Restores a true dual-stack wildcard bind for `--host ::`. The upstream web
# app and its `dsh-host-webserver` both reject any unspecified address
# twice: once at the CLI in `dsh-web-app/lib/startup.js` and once in the
# server's zod `host` config transform in `dsh-host-webserver/lib/index.js`.
# Both guards are what turn `--host ::` into the fatal "unspecified
# (wildcard) address" error. Each guard is a single throw guarded by a
# boolean predicate -- `isWildcardHost(options.host)` at the CLI and
# `isWildcardAddress(parsed)` in the config -- so both are neutralised at
# the source by forcing that predicate to `false`. Nothing else is touched:
# the bind still goes through `net.Server.listen`, and a `::` listener on a
# host with `net.ipv6.bindv6only=0` (the Linux default) accepts both IPv4
# and IPv6 on every interface, which is the wildcard behaviour the user
# asked for -- not one rewritten concrete address.
#
# The upstream rationale for the guards (the API runs `session.prompt` as
# shell, so an all-interface bind is remote code execution) is a real trade,
# not an oversight; this removes the bind restriction, so the operator is
# responsible for the network exposure and for `--trusted-host` on any
# non-loopback origin.
{
  name = "wildcard-bind";
  summary = "the wildcard-address guards no longer refuse `--host ::`";
  steps = [
    {
      kind = "diff";
      target = "dsh-web-app/lib/startup.js";
      diff = ''
        --- a/lib/startup.js
        +++ b/lib/startup.js
        @@ -45,7 +45,7 @@
         	const program = webCommand();
         	program.action(() => {
         		const options = program.opts();
        -		if (options.host !== void 0 && isWildcardHost(options.host)) program.error(`error: --host ''${options.host} is an unspecified (wildcard) address, which is not supported: binding every interface would expose remote code execution to the network; bind one concrete IPv4 or IPv6 address instead`);
        +		if (options.host !== void 0 && false) program.error(`error: --host ''${options.host} is an unspecified (wildcard) address, which is not supported: binding every interface would expose remote code execution to the network; bind one concrete IPv4 or IPv6 address instead`);
         		if (options.port !== void 0 && !/^\d+$/.test(options.port)) program.error(`error: --port must be a number, got ''${JSON.stringify(options.port)}`);
         		let tls;
         		if (options.tlsCert !== void 0 && options.tlsKey !== void 0) tls = {
      '';
      expect = [
        "options.host !== void 0 && false"
      ];
    }
    {
      kind = "diff";
      target = "dsh-host-webserver/lib/index.js";
      diff = ''
        --- a/lib/index.js
        +++ b/lib/index.js
        @@ -304,7 +304,7 @@
         		host: z.transform(z.string(), (value) => {
         			const parsed = parseIpLiteral(value);
         			if (parsed === void 0) throw notLiteralError(value);
        -			if (isWildcardAddress(parsed)) throw new Error(`webserver: host ''${JSON.stringify(value)} is an unspecified (wildcard) address, which is not supported: binding every interface would expose remote code execution to the network; bind one concrete IPv4 or IPv6 address of a local interface instead`);
        +			if (false) throw new Error(`webserver: host ''${JSON.stringify(value)} is an unspecified (wildcard) address, which is not supported: binding every interface would expose remote code execution to the network; bind one concrete IPv4 or IPv6 address of a local interface instead`);
         			return value;
         		}).required(),
         		port: z.natural().max(65535).required(),
      '';
      expect = [
        "if (false) throw new Error"
      ];
    }
  ];
}
