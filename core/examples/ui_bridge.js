// A stand-in for Tauri's bridge (ui_harness): every invoke goes to the harness, which answers it
// with the real Ember module; its events and streams come back by long polling, in order.
(function () {
  const callbacks = {};
  let next = 0;
  /** Listeners by id: { event, handler }. */
  const listeners = {};
  /** Each stream's next message index (Tauri's Channel keeps the order by it). */
  const sent = {};

  async function post(cmd, args) {
    const r = await fetch("/invoke", { method: "POST", headers: { "content-type": "application/json" }, body: JSON.stringify({ cmd, args }) });
    const j = await r.json();
    if ("error" in j) throw j.error;
    return j.ok;
  }

  window.__TAURI_INTERNALS__ = {
    metadata: { currentWindow: { label: "main" }, currentWebview: { windowLabel: "main", label: "main" } },
    transformCallback(f, once) {
      const id = ++next;
      callbacks[id] = once ? (v) => (delete callbacks[id], f(v)) : f;
      return id;
    },
    unregisterCallback(id) {
      delete callbacks[id];
    },
    convertFileSrc: (p) => p,
    async invoke(cmd, args) {
      args = args || {};
      if (cmd === "plugin:event|listen") {
        listeners[args.handler] = { event: args.event, handler: args.handler };
        return args.handler;
      }
      if (cmd === "plugin:event|unlisten") {
        delete listeners[args.eventId];
        return null;
      }
      if (cmd === "module_stream") {
        const id = args.channel.id;
        sent[id] = 0;
        return post(cmd, { ...args, channel: id });
      }
      return post(cmd, args);
    },
  };
  window.__TAURI_EVENT_PLUGIN_INTERNALS__ = {
    unregisterListener(_event, id) {
      delete listeners[id];
    },
  };

  window.__harness = { events: 0 };
  (async function poll() {
    let since = 0;
    for (;;) {
      try {
        const j = await (await fetch("/events?since=" + since)).json();
        for (const e of j.events) {
          since = e.n;
          window.__harness.events = since;
          if (e.channel !== undefined) {
            const cb = callbacks[e.channel];
            if (cb) cb({ index: sent[e.channel]++, message: e.payload });
          } else {
            for (const l of Object.values(listeners)) if (l.event === e.event) callbacks[l.handler]?.({ event: e.event, id: l.handler, payload: e.payload });
          }
        }
      } catch {
        await new Promise((r) => setTimeout(r, 300));
      }
    }
  })();
})();
