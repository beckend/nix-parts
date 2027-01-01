# The interactive terminal panel loses fish's startup terminal queries.
#
# BrowserTerminal feeds every PTY chunk through a headless xterm instance (for
# screen snapshots and reads) and broadcasts the raw chunk only to attached
# browser followers. Peers such as fish 4.10 emit a Primary Device Attribute
# query within a few milliseconds of spawning, before the browser attaches; the
# headless parser consumes it, the serializer's opening snapshot contains no
# trace of it, and nobody replies. Fish then waits its 10-second query timeout
# before showing the prompt.
#
# The headless emulator now answers its own generated protocol replies while no
# attachment holds input control, inside the same ordered output operation and
# before later input. Once a browser attachment holds input control, its
# xterm.js continues to answer queries received in live output, so replies are
# never duplicated. Reply writes are best-effort; the terminal process outcome
# and input writes still report transport failure.
{
  name = "terminal-protocol-replies";
  summary = "answer startup terminal-protocol queries before a browser attaches";
  steps = [
    {
      kind = "diff";
      target = "dsh-api-terminal-controller/lib/index.js";
      diff = ''
        --- a/lib/index.js
        +++ b/lib/index.js
        @@ -496,6 +496,8 @@
         	serializer;
         	followers = /* @__PURE__ */ new Set();
         	sequence = 0;
        +	/** Headless-emulator protocol replies collected for the output chunk being applied. */
        +	outputReplies;
         	operations = Promise.resolve();
         	drained;
         	/** Provider completion precedes output drainage and the published exit state. */
        @@ -529,6 +531,12 @@
         		});
         		this.serializer = new SerializeAddon();
         		this.screen.loadAddon(this.serializer);
        +		// A browser attachment answers protocol queries through its own xterm.js. Before an attachment
        +		// holds input control, the headless emulator answers so queries emitted during startup are not
        +		// lost when the opening snapshot is rendered.
        +		this.screen.onData((data) => {
        +			if (this.controller === void 0 && this.closing === void 0 && !this.exited) this.outputReplies?.push(data);
        +		});
         		this.drained = this.consume();
         	}
         	/**
        @@ -938,15 +946,28 @@
         	async output(data) {
         		if (data.length === 0) return;
         		await this.enqueue(async () => {
        -			await new Promise((resolve) => {
        -				this.screen.write(data, resolve);
        -			});
        +			const replies = [];
        +			this.outputReplies = replies;
        +			try {
        +				await new Promise((resolve) => {
        +					this.screen.write(data, resolve);
        +				});
        +			} finally {
        +				this.outputReplies = void 0;
        +			}
         			this.broadcast({
         				type: "output",
         				sequence: ++this.sequence,
         				data
         			});
         			this.advance();
        +			for (const reply of replies) {
        +				try {
        +					await this.handle.write(reply);
        +				} catch (_replyWriteFailure) {
        +					// Reply writes are best-effort; process completion and input writes report terminal transport failure.
        +				}
        +			}
         		});
         	}
         };
      '';
      expect = [
        "this.outputReplies?.push(data);"
        "this.outputReplies = replies;"
        "const replies = [];"
        "await this.handle.write(reply);"
      ];
    }
  ];
}
