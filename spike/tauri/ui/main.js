// Lab drawer logic (OS-integration checks). The panel itself lives in panel.js. Without Tauri (a plain browser)
// only the drawer toggle works.
const $ = (id) => document.getElementById(id);
const toggleLab = () => ($("lab").hidden = !$("lab").hidden);
document.addEventListener("keydown", (e) => {
  if (e.metaKey && e.shiftKey && e.key.toLowerCase() === "l") { e.preventDefault(); toggleLab(); }
});
if (window.__TAURI__) {
const { invoke } = window.__TAURI__.core;
const { listen } = window.__TAURI__.event;

const logList = $("log");
listen("log", ({ payload }) => {
  const li = document.createElement("li");
  li.textContent = payload;
  logList.prepend(li);
  while (logList.children.length > 200) logList.lastChild.remove();
});
listen("placement", ({ payload: p }) => {
  $("placement").textContent =
    `cursor (${p.cursor.map(Math.round).join(", ")})\n` +
    `monitor ${p.monitor} @${p.scale.toFixed(2)}x\n` +
    `work area (${p.work_area.join(", ")})\n` +
    `size ${p.size_before.join("x")}` +
    (p.size_after.join() !== p.size_before.join() ? ` -> ${p.size_after.join("x")}` : "") +
    `\npos (${p.position.join(", ")})`;
});

document.addEventListener("keydown", (e) => {
  if (e.key === "Escape") invoke("hide");
});

const status = (id, promise) =>
  promise.then((v) => ($(id).textContent = v ?? "ok")).catch((e) => ($(id).textContent = `エラー: ${e}`));

$("shortcut-set").onclick = () => status("shortcut-status", invoke("set_shortcut", { accelerator: $("shortcut").value }));

document.querySelectorAll("[data-notify]").forEach((b) =>
  b.addEventListener("click", () =>
    invoke("notify", {
      via: b.dataset.notify,
      title: `Patrol spike (${b.dataset.notify})`,
      body: "CIが失敗しました: tokibi/patrol #128",
      url: $("notify-url").value,
    }).catch(() => {})
  )
);

$("counts-set").onclick = () =>
  status(
    "counts-status",
    invoke("set_counts", {
      counts: [
        { name: "デフォルト", glyph: "◆", count: Number($("count-a").value) },
        { name: "レビュー", glyph: "●", count: Number($("count-b").value) },
      ],
      style: document.querySelector('input[name="count-style"]:checked').value,
    })
  );

$("gh-run").onclick = () => status("gh-status", invoke("gh_token", { host: $("gh-host").value }));

(async () => {
  const os = await invoke("platform");
  $("platform").textContent = os;
  $("shortcut-status").textContent = "起動時に登録済み";
  if (os === "windows") document.querySelector('input[name="count-style"][value="badge"]').checked = true;
  if (os === "macos") {
    $("mac-only").hidden = false;
    const s = await invoke("settings");
    document.querySelector(`input[name="mac-panel"][value="${s.mac_panel}"]`).checked = true;
    document.querySelectorAll('input[name="mac-panel"]').forEach((r) =>
      r.addEventListener("change", () => invoke("set_mac_panel", { mode: r.value }))
    );
  }
})();
}
