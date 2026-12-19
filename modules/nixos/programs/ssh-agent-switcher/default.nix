# ssh-agent-switcher as an optional NixOS part: the same config that
# /etc/nixos ships unconditionally in configs/base/programs/ssh-agent-switcher.nix,
# gated here behind programs.ssh-agent-switcher.enable. The daemon comes from
# nixpkgs (ssh-agent-switcher); the package is overridable.
{
  config,
  lib,
  pkgs,
  ...
}:
let
  cfg = config.programs.ssh-agent-switcher;

  # The socket the daemon listens on: a per-user private runtime directory,
  # created by RuntimeDirectory below and removed with it. Chosen over the
  # tool's /tmp default so the path is guaranteed user-private. Rendered as
  # literal $XDG_RUNTIME_DIR on purpose: the same string is valid sh and
  # fish, and both channels that need it (sshd sessions) always have it,
  # set by pam_systemd.
  socket-path = "\${XDG_RUNTIME_DIR}/ssh-agent-switcher/agent";
in
{
  options.programs.ssh-agent-switcher = {
    enable = lib.mkEnableOption ''
      ssh-agent-switcher, the stable-socket daemon that re-scans sshd's
      transient agent sockets on every client request and proxies to the
      live one, so tmux/zellij sessions survive ssh reconnects
    '';

    package = lib.mkPackageOption pkgs "ssh-agent-switcher" { };
  };

  config = lib.mkIf cfg.enable {
    # The daemon exposes one STABLE socket and, on every client request,
    # re-scans sshd's transient agent sockets and proxies to the live one.
    # That is what keeps a tmux/zellij session working across ssh reconnects:
    # the multiplexer's env keeps pointing at the stable path while the real
    # forwarded socket behind it changes per connection.
    #
    # systemd runs the binary in its FOREGROUND mode on purpose: the unit is
    # the supervisor, so --daemon (its pid-file/lock/log machinery) would be
    # redundant and would hide logs from journald. Candidate discovery uses
    # the default --agents-dirs, which already recognizes both sshd naming
    # schemes (/tmp/ssh-XXXX/agent.UID before OpenSSH 10.1, ~/.ssh/agent*
    # after). The LOCAL agent is deliberately NOT added as a candidate: the
    # daemon probes candidates in parallel and keeps the first responsive
    # one, so a forwarded and the local agent alive at once would make the
    # serving identity nondeterministic. The two socket namespaces stay
    # disjoint instead, mirroring the rest of configs/base/programs/ssh.nix.
    #
    # No ordering dependency on the local ssh-agent unit: they own different
    # sockets and never touch each other's files.
    systemd.user.services.ssh-agent-switcher = lib.mkIf config.services.openssh.enable {
      description = "Stable SSH agent socket proxying to sshd-forwarded agents";
      wantedBy = [ "default.target" ];

      serviceConfig = {
        ExecStart = "${lib.getExe cfg.package} --socket-path %t/ssh-agent-switcher/agent";
        RuntimeDirectory = "ssh-agent-switcher";
        RuntimeDirectoryMode = "0700";
        Restart = "on-failure";
        RestartSec = "1s";

        # The daemon only needs AF_UNIX on both sides, its own runtime dir,
        # read access to $HOME/.ssh (10.1+ transient sockets) and /tmp.
        NoNewPrivileges = true;
        PrivateTmp = true;
        ProtectSystem = "strict";
        ProtectHome = "read-only";
        ProtectKernelTunables = true;
        ProtectKernelModules = true;
        ProtectControlGroups = true;
        RestrictAddressFamilies = "AF_UNIX";
        RestrictNamespaces = true;
        LockPersonality = true;
        MemoryDenyWriteExecute = true;
        CapabilityBoundingSet = [ ];
        SystemCallArchitectures = "native";
      };
    };

    # bash and every other POSIX login shell reach this through /etc/profile,
    # the same channel programs.ssh.startAgent uses for its guarded local
    # export (that one stays a no-op here: its `[ -z "$SSH_AUTH_SOCK" ]`
    # guard can only fire when this rewrite did not, and vice versa -- mkAfter
    # keeps this snippet after it in the merged /etc/profile).
    #
    # sshd hands a forwarded agent socket to the session only when the client
    # asked for it (`ssh -A`), so "SSH_AUTH_SOCK matches one of sshd's two
    # transient naming schemes" is a precise test for "this session has
    # forwarding". Anything else -- unset, the local systemd agent at
    # $XDG_RUNTIME_DIR/ssh-agent, a third-party agent socket -- is left
    # alone: an unconditional rewrite would point every local shell at a
    # daemon that has no local agent in its candidate set, and a clobbered
    # forwarded socket is the exact failure mode documented in
    # configs/base/programs/ssh.nix.
    environment.extraInit = lib.mkIf config.services.openssh.enable (
      lib.mkAfter ''
        if [ -n "$SSH_AUTH_SOCK" ]; then
          case "$SSH_AUTH_SOCK" in
            /tmp/ssh-*/agent.*|"$HOME"/.ssh/agent*)
              # Only when the daemon's socket already exists: the service
              # starts with the user manager, milliseconds after the session
              # is set up, so this is false only in the first moments of a
              # first-ever login. Keeping the transient socket then leaves
              # the session fully working; only the reconnect-persistence is
              # deferred to the next one. No sleeps in shell startup.
              if [ -S "${socket-path}" ]; then
                export SSH_AUTH_SOCK="${socket-path}"
              fi
              ;;
          esac
        fi
      ''
    );

    # fish does not read /etc/profile; the NixOS fish module renders this
    # into /etc/fish/loginShellInit.fish, sourced when `status is-login` --
    # the same hook family as the local-agent export in
    # configs/base/operating_system/shell.nix (interactiveShellInit), whose
    # `not set -q SSH_AUTH_SOCK` guard cannot conflict with this one.
    programs.fish.loginShellInit = lib.mkIf config.services.openssh.enable (
      lib.mkAfter ''
        if set -q SSH_AUTH_SOCK; and set -q XDG_RUNTIME_DIR
          and begin
            string match -q '/tmp/ssh-*/agent.*' -- $SSH_AUTH_SOCK
            or string match -q "$HOME/.ssh/agent*" -- $SSH_AUTH_SOCK
          end
          and test -S "$XDG_RUNTIME_DIR/ssh-agent-switcher/agent"
            set -gx SSH_AUTH_SOCK "$XDG_RUNTIME_DIR/ssh-agent-switcher/agent"
        end
      ''
    );
  };
}
