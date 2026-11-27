(() => {
  if (!window.ipc || window.top !== window) return;
  const send = window.ipc.postMessage.bind(window.ipc);
  const token = "__TOKEN__";
  window.addEventListener("keydown", (e) => {
    if (!e.isTrusted) return;
    const ctrl = e.ctrlKey && !e.altKey, shift = e.shiftKey, code = e.code;
    let cmd = null;
    if (ctrl && shift) {
      cmd = { KeyL: "vault_fill", KeyP: "palette", KeyN: "newprivate", KeyT: "reopen", Tab: "prev_tab" }[code];
    } else if (ctrl) {
      cmd = {
        KeyT: "newtab", KeyW: "close", KeyL: "focus_address", KeyD: "bookmark_toggle",
        KeyH: "open_history", KeyJ: "open_downloads", Tab: "next_tab",
        Equal: "zoom_in", NumpadAdd: "zoom_in", Minus: "zoom_out", NumpadSubtract: "zoom_out",
        Digit0: "zoom_reset",
      }[code];
      if (/^Digit[1-9]$/.test(code)) cmd = "tab_" + code.slice(5);
    } else if (code === "F11" && !shift && !e.altKey) {
      cmd = "fullscreen";
    }
    if (typeof cmd === "string") {
      e.preventDefault();
      e.stopImmediatePropagation();
      send(token + ":" + cmd);
    }
  }, true);
})();
