# The headless profile mounted NO filesystem provider, so every dsh-tool-* row that injects
# `fs` failed to load and the whole fs suite registered no tools at all -- not even upstream's
# own read/edit. Mount dsh-fs-local the way dsh-sdk-minimal does (id: filesystem) inside the
# headless bundle's own patch layer, and disable the fs-sandbox row that wraps its own provider
# and collides with it: the suite then comes up with its own default-on flags and the patched
# multiedit/read_many appear alongside them with nothing extra enabled anywhere.
{
  name = "headless-fs";
  summary = "the headless profile mounts a filesystem provider so its fs tools register";
  steps = [
    {
      kind = "replace";
      target = "dsh-headless/cordis.patch.yml";
      needle = "    # Reads its task and run options from the ordinary headlessStartup provider\.";
      replacement = "    # The one-shot runner over dsh-base had no filesystem provider, so every dsh-tool-* row\\n    # that injects `fs` failed to load and the suite registered no tools at all. Mount the\\n    # local provider exactly the way dsh-sdk-minimal does -- its proven pairing, and the\\n    # fs-sandbox row is disabled here because it wraps its own provider and collides with it:\\n    # tool-fs and its readers/editors come up with their own default-on flags, nothing extra\\n    # enabled anywhere.\\n    - id: filesystem\\n      name: '@deepseek-ai/dsh-fs-local'\\n\\n    - id: fs-sandbox\\n      disabled: true\\n\\n    # Reads its task and run options from the ordinary headlessStartup provider.";
      expect = [
        "id: filesystem"
        "@deepseek-ai/dsh-fs-local"
        "id: fs-sandbox"
        "disabled: true"
      ];
    }
  ];
}
