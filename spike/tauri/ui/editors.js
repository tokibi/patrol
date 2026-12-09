// The screens the panel's buttons open (App/PanelView.swift InlineQueryEditor / InlineChannelEditor and their modal
// dialog, App/QueryEditorView.swift, App/SymbolPalettePicker.swift, App/SettingsView.swift GeneralSettingsView and
// the settings pane), with the Core logic they depend on (QueryForm, ChannelConfigStore, QueryConfigStore, HostStore).
//
// Data flow is Patrol's, against an in-memory copy of the stores (model.js `persisted`): an editor loads the stores
// when it appears, writes them on every change, and the displayed state follows the same way AppState does
// (channel edits reach the sidebar and the menu bar at once through reloadChannels; query edits reach it when the
// dialog closes). Nothing is written to disk, so a restart returns to the fixture.
(function () {
  "use strict";
  let ctx = null; // { store, sf, attachThumb, redraw, afterChannelsChanged }
  const $ = (id) => document.getElementById(id);

  // ------------------------------------------------------------------ tiny DOM helper
  function h(tag, attrs, ...children) {
    const el = document.createElement(tag);
    for (const [k, v] of Object.entries(attrs || {})) {
      if (v == null || v === false) continue;
      if (k === "class") el.className = v;
      else if (k === "html") el.innerHTML = v;
      else if (k.startsWith("on")) el.addEventListener(k.slice(2), v);
      else el.setAttribute(k, v === true ? "" : v);
    }
    for (const c of children.flat()) if (c != null && c !== false) el.append(c.nodeType ? c : document.createTextNode(c));
    return el;
  }

  // ------------------------------------------------------------------ QueryForm (Core/QueryForm.swift)
  const QUALIFIER = { reviewRequested: "review-requested:@me", authored: "author:@me", assigned: "assignee:@me", mentioned: "mentions:@me" };
  const defaultForm = () => ({ kind: "pullRequest", involvement: "reviewRequested", includeLabels: [], excludeLabels: [], repo: "" });
  const sameForm = (a, b) => JSON.stringify(a) === JSON.stringify(b);

  function buildQuery(f) {
    const parts = ["is:open", f.kind === "pullRequest" ? "is:pr" : "is:issue"];
    if (f.involvement) parts.push(QUALIFIER[f.involvement]);
    parts.push(...f.includeLabels.map((l) => `label:${l}`));
    parts.push(...f.excludeLabels.map((l) => `-label:${l}`));
    if (f.repo) parts.push(f.repo.startsWith("org:") ? f.repo : `repo:${f.repo}`);
    return parts.join(" ");
  }

  /** QueryForm(parsing:). null = the search string cannot be shown as a form. */
  function parseQuery(query) {
    if (query.includes('"')) return null;
    let isOpen = false, kind = null, involvement = null, repo = "";
    const includeLabels = [], excludeLabels = [];
    for (const token of query.split(" ").filter(Boolean)) {
      const inv = Object.keys(QUALIFIER).find((k) => QUALIFIER[k] === token);
      if (token === "is:open") isOpen = true;
      else if (token === "is:pr") { if (kind) return null; kind = "pullRequest"; }
      else if (token === "is:issue") { if (kind) return null; kind = "issue"; }
      else if (inv) { if (involvement) return null; involvement = inv; }
      else if (token.startsWith("label:")) includeLabels.push(token.slice("label:".length));
      else if (token.startsWith("-label:")) excludeLabels.push(token.slice("-label:".length));
      else if (token.startsWith("repo:")) { if (repo) return null; repo = token.slice("repo:".length); }
      else if (token.startsWith("org:")) { if (repo) return null; repo = token; }
      else return null;
    }
    if (!isOpen || !kind) return null;
    return { kind, involvement, includeLabels, excludeLabels, repo };
  }
  const parseLabels = (text) => text.split(",").map((s) => s.trim()).filter(Boolean);

  // ------------------------------------------------------------------ native-looking controls
  // The controls SwiftUI's grouped Form draws on macOS: pop-up button (Picker), switch (Toggle), borderless text
  // field, bordered push button. Look and metrics were measured on a real Mac (editors.css).

  let openMenuState = null;
  function closeMenu() {
    if (!openMenuState) return;
    openMenuState.el.remove();
    document.removeEventListener("pointerdown", openMenuState.away, true);
    document.removeEventListener("keydown", openMenuState.key, true);
    openMenuState.anchor.classList.remove("open");
    openMenuState = null;
  }

  /** The NSMenu a pop-up button shows: the selected item sits over the button, check mark on it. */
  function openMenu(anchor, options, selectedIndex, onPick) {
    closeMenu();
    const panel = $("panel");
    const el = h("div", { class: "nsmenu", role: "menu" });
    let active = selectedIndex;
    const items = options.map((o, i) => {
      const item = h("div", { class: "mi", role: "menuitem" },
        h("span", { class: "chk" }, i === selectedIndex ? "✓" : ""), h("span", { class: "t" }, o.label));
      item.addEventListener("pointermove", () => highlight(i));
      item.addEventListener("click", (e) => { e.stopPropagation(); closeMenu(); onPick(o.value); });
      el.append(item);
      return item;
    });
    const highlight = (i) => { active = i; items.forEach((it, n) => it.classList.toggle("hl", n === i)); };
    panel.append(el);
    highlight(selectedIndex);
    const pr = panel.getBoundingClientRect(), ar = anchor.getBoundingClientRect(), mr = el.getBoundingClientRect();
    const ITEM = 24, PAD = 5;
    // Pop-up (not pull-down) menus open with the selected item over the button's value.
    let top = ar.top - pr.top + ar.height / 2 - (PAD + Math.max(selectedIndex, 0) * ITEM + ITEM / 2);
    let left = ar.right - pr.left - mr.width + 6;
    top = Math.max(8, Math.min(top, pr.height - 8 - mr.height));
    left = Math.max(8, Math.min(left, pr.width - 8 - mr.width));
    el.style.top = `${Math.round(top)}px`;
    el.style.left = `${Math.round(left)}px`;
    anchor.classList.add("open");
    const away = (e) => { if (!el.contains(e.target)) { closeMenu(); if (anchor.contains(e.target)) { e.stopPropagation(); e.preventDefault(); } } };
    const key = (e) => {
      if (e.key === "Escape") { e.stopImmediatePropagation(); e.preventDefault(); closeMenu(); }
      else if (e.key === "ArrowDown") { e.preventDefault(); highlight((active + 1) % options.length); }
      else if (e.key === "ArrowUp") { e.preventDefault(); highlight((active - 1 + options.length) % options.length); }
      else if (e.key === "Enter" || e.key === " ") { e.preventDefault(); e.stopImmediatePropagation(); closeMenu(); onPick(options[active].value); }
    };
    document.addEventListener("pointerdown", away, true);
    document.addEventListener("keydown", key, true);
    openMenuState = { el, away, key, anchor };
  }

  const POP_SVG = '<svg viewBox="0 0 8 11" width="8" height="11" aria-hidden="true"><path d="M0.9 4.1 4 1l3.1 3.1M0.9 6.9 4 10l3.1-3.1" fill="none" stroke="currentColor" stroke-width="1.4" stroke-linecap="round" stroke-linejoin="round"/></svg>';

  /** Picker in a grouped Form (borderless value + round chevron badge) or bordered (outside a Form). */
  function popup({ options, get, set, bordered = false, emptyLabel = "" }) {
    const text = h("span", { class: "v" });
    const el = h("button", { type: "button", class: `pop${bordered ? " bordered" : ""}` }, text,
      h("span", { class: "bub", html: POP_SVG }));
    const refresh = () => {
      const opts = options();
      const current = opts.find((x) => x.value === get());
      if (bordered) {
        // sized to the widest item, like NSPopUpButton: every label shares one grid cell, only the current one shows
        text.replaceChildren(...opts.map((o) => h("span", { class: o === current ? "cur" : "sz" }, o.label)));
      } else text.textContent = current ? current.label : emptyLabel;
    };
    el.addEventListener("click", () => {
      if (el.classList.contains("open")) return closeMenu();
      const opts = options();
      openMenu(el, opts, opts.findIndex((o) => o.value === get()), (v) => { set(v); refresh(); });
    });
    refresh();
    el.refresh = refresh;
    return el;
  }

  function toggle({ get, set, label }) {
    const el = h("button", { type: "button", class: "sw", role: "switch", "aria-label": label });
    const refresh = () => { el.classList.toggle("on", !!get()); el.setAttribute("aria-checked", !!get()); };
    el.addEventListener("click", () => { set(!get()); refresh(); });
    refresh();
    return el;
  }

  function textField({ get, set, prompt = "", mono = false, onSubmit }) {
    const el = h("input", { class: `ftext${mono ? " mono" : ""}`, type: "text", spellcheck: "false", autocomplete: "off", placeholder: prompt });
    el.value = get();
    el.addEventListener("input", () => set(el.value));
    if (onSubmit) el.addEventListener("keydown", (e) => { if (e.key === "Enter") { e.stopPropagation(); onSubmit(); } });
    return el;
  }

  const button = (title, onclick, extra = {}) => h("button", { type: "button", class: `pbtn${extra.default ? " default" : ""}`, ...extra.attrs, onclick }, title);

  const frow = (...children) => h("div", { class: "frow" }, ...children);
  const flabel = (t) => h("span", { class: "flabel" }, t);
  const fcard = (...rows) => h("div", { class: "fcard" }, ...rows);

  // ------------------------------------------------------------------ DeleteConfirmButton / DestructiveButtonLabel
  function destructiveLabel(title, { emphasized = false } = {}) {
    return h("span", { class: `dlabel${emphasized ? " emph" : ""}` }, title);
  }

  /** Two-step confirm; the confirming state resets after 4 s. */
  function deleteConfirmButton({ help, onConfirm }) {
    let confirming = false, timer = null;
    const el = h("button", { type: "button", class: "dbtn", title: help });
    const render = () => {
      el.replaceChildren(destructiveLabel(confirming ? "本当に削除する" : "削除...", { emphasized: confirming }));
      el.title = confirming ? "もう一度クリックで確定" : help;
      clearTimeout(timer);
      if (confirming) timer = setTimeout(() => { confirming = false; render(); }, 4000);
    };
    el.addEventListener("click", () => { if (confirming) { clearTimeout(timer); onConfirm(); } else { confirming = true; render(); } });
    render();
    return el;
  }

  // ------------------------------------------------------------------ modal dialog (PanelView.dialog)
  let dialogState = null; // { layer, onClose }

  function placeDialog() {
    if (!dialogState) return;
    const { dlg } = dialogState;
    const w = $("panel").clientWidth, hgt = $("panel").clientHeight;
    dlg.style.left = `${Math.round((w - 480) / 2)}px`;
    dlg.style.top = `${Math.round((hgt - dlg.offsetHeight) / 2)}px`;
  }

  /** Opens the in-panel modal: dimmed backdrop, title row with close, divider, content of a fixed height. */
  function openDialog({ title, height, onClose, content }) {
    const close = h("button", { type: "button", class: "ibtn s24", title: "閉じる", html: ctx.sf("xmark", 12) });
    close.addEventListener("click", () => onClose());
    const body = h("div", { class: "dlg-body", style: `height:${height}px` }, content);
    const dlg = h("div", { class: "dlg" },
      h("div", { class: "dlg-head" }, h("span", { class: "f-heading" }, title), h("span", { class: "spacer" }), close),
      h("div", { class: "dlg-hr" }), body);
    const scrim = h("div", { class: "dlg-scrim" });
    scrim.addEventListener("click", () => onClose());
    const layer = h("div", { class: "dlg-layer" }, scrim, dlg);
    $("panel").append(layer);
    // A Form taller than its frame opens scrolled to the end (measured: the first card sits 4 and 6 px above its
    // natural 20 px inset in the query and channel editors).
    layer.querySelectorAll(".form").forEach((f) => {
      f._quiet = true; // the opening position is not a scroll the user did: keep the overlay thumb hidden
      f.scrollTop = f.scrollHeight;
      setTimeout(() => { f._quiet = false; }, 100);
      ctx.attachThumb(f);
    });
    dialogState = { layer, dlg, onClose };
    placeDialog();
    return layer;
  }

  function removeDialog() {
    closeMenu();
    if (!dialogState) return;
    const { layer } = dialogState;
    dialogState = null;
    layer.classList.add("out");
    layer.addEventListener("animationend", () => layer.remove(), { once: true });
    setTimeout(() => layer.remove(), 400);
  }

  // ------------------------------------------------------------------ query editor (InlineQueryEditor + QueryEditorView)
  function openQueryEditor(queryID) {
    const onDone = () => closeQueryEditor();
    openDialog({ title: "クエリ設定", height: 480, onClose: onDone, content: inlineQueryEditor(queryID, onDone) });
  }

  function closeQueryEditor() {
    removeDialog();
    ctx.store.reloadConfigs();     // state.configs = QueryConfigStore().load()
    ctx.redraw();
  }

  function inlineQueryEditor(queryID, onDone) {
    const { store } = ctx;
    const queries = store.queryStore.load();
    const save = () => store.queryStore.save(queries);
    const query = queries.find((q) => q.id === queryID);
    if (!query) return h("div", { class: "notfound" }, "クエリが見つかりません");
    return queryEditorView({
      query, save, onDone,
      onDelete: () => { queries.splice(queries.indexOf(query), 1); save(); onDone(); },
    });
  }

  function queryEditorView({ query, save, onDone, onDelete }) {
    const { store } = ctx;
    const hosts = store.hostStore.load();
    const channels = store.channelStore.load();
    let useForm = true, showsHint = false;
    let form = defaultForm();
    let includeText = "", excludeText = "";
    let modeHover = false;

    const sec1 = h("div", { class: "fsec" });
    const cond = h("div", { class: "fsec" });
    const chip = h("div", { class: "chip-box" });
    const chipText = h("div", { class: "qchip" });
    chip.append(chipText);
    const scroller = h("div", { class: "form" }, sec1, cond);

    // ---- attribute section: name, host (only with 2+ hosts), channel
    const nameField = textField({ get: () => query.name, set: (v) => { query.name = v; save(); } });
    const rows1 = [frow(flabel("名前"), nameField)];
    if (hosts.length > 1) {
      rows1.push(frow(flabel("ホスト"), popup({
        options: () => hosts.map((x) => ({ value: x.id === store.DOT_COM_HOST_ID ? "" : x.id, label: x.hostname })),
        get: () => query.hostID ?? "",
        set: (v) => { query.hostID = v || null; save(); },
      })));
    }
    rows1.push(frow(flabel("チャンネル"), popup({
      options: () => channels.map((c) => ({ value: c.id, label: c.name })),
      get: () => query.channelID,
      set: (v) => { query.channelID = v; save(); },
    })));
    sec1.append(fcard(...rows1));

    // ---- state changes, in the order QueryEditorView's onChange handlers run
    function formChanged() { if (useForm) { query.searchQuery = buildQuery(form); save(); chipText.textContent = query.searchQuery; chipText.title = query.searchQuery; } }
    function loadFormFromQuery() {
      const parsed = parseQuery(query.searchQuery);
      if (parsed) {
        const before = form;
        form = parsed;
        includeText = parsed.includeLabels.join(", ");
        excludeText = parsed.excludeLabels.join(", ");
        useForm = true;
        if (!sameForm(before, form)) formChanged();   // onChange(of: form) rewrites the search string from the form
      } else {
        useForm = false;
      }
    }
    function setUseForm(next) {
      useForm = next;
      if (next) {
        // detail -> form: a string the form cannot express stays in detail mode
        if (parseQuery(query.searchQuery)) { loadFormFromQuery(); showsHint = false; }
        else { useForm = false; showsHint = true; }
      }
      renderCond();
      renderChip();
    }

    function renderChip() {
      chip.hidden = !useForm;
      chipText.textContent = query.searchQuery;
      chipText.title = query.searchQuery;
    }

    function renderCond() {
      const rows = [];
      if (useForm) {
        rows.push(
          frow(flabel("種別"), popup({
            options: () => [{ value: "pullRequest", label: "Pull Request" }, { value: "issue", label: "Issue" }],
            get: () => form.kind, set: (v) => { form = { ...form, kind: v }; formChanged(); },
          })),
          frow(flabel("対象"), popup({
            options: () => [
              { value: "reviewRequested", label: "レビュー依頼されている" }, { value: "authored", label: "自分が作成した" },
              { value: "assigned", label: "アサインされている" }, { value: "mentioned", label: "メンションされている" },
              { value: "", label: "指定なし" }],
            get: () => form.involvement ?? "", set: (v) => { form = { ...form, involvement: v || null }; formChanged(); },
          })),
          frow(flabel("ラベル"), textField({
            get: () => includeText, prompt: "カンマ区切り(例: bug, need_review)",
            set: (v) => { includeText = v; form = { ...form, includeLabels: parseLabels(v) }; formChanged(); },
          })),
          frow(flabel("除外ラベル"), textField({
            get: () => excludeText, prompt: "カンマ区切り",
            set: (v) => { excludeText = v; form = { ...form, excludeLabels: parseLabels(v) }; formChanged(); },
          })),
          frow(flabel("リポジトリ"), textField({
            get: () => form.repo, prompt: "owner/name または org:name",
            set: (v) => { form = { ...form, repo: v }; formChanged(); },
          })));
      } else {
        rows.push(frow(flabel("検索式"), textField({
          get: () => query.searchQuery, mono: true,
          set: (v) => { query.searchQuery = v; save(); showsHint = false; hint.hidden = true; },
        })));
      }
      const mode = h("button", { type: "button", class: "mode-link" }, useForm ? "検索式を直接編集" : "フォームで編集");
      mode.addEventListener("click", () => setUseForm(!useForm));
      const hint = h("div", { class: "fhint caution", hidden: !showsHint }, "この検索式はフォームで表現できないため、詳細モードでのみ編集できます");
      const parts = [
        h("div", { class: "fhead" }, h("span", {}, "条件"), h("span", { class: "spacer" }), mode),
        fcard(...rows)];
      if (!useForm) parts.push(h("div", { class: "ffoot" },
        h("div", {}, "GitHubの検索構文を利用できます(例: is:open is:pr review-requested:@me label:need_review)"), hint));
      cond.classList.toggle("empty-foot", useForm);
      cond.replaceChildren(...parts);
    }

    // ---- footer: delete (left), 完了 (right)
    const footer = h("div", { class: "dfoot" },
      onDelete ? deleteConfirmButton({ help: "このクエリを削除", onConfirm: onDelete }) : null,
      h("span", { class: "spacer" }), button("完了", onDone, { default: true }));

    loadFormFromQuery();
    renderCond();
    renderChip();
    return h("div", { class: "qeditor" }, scroller, chip, footer);
  }

  // ------------------------------------------------------------------ channel editor (InlineChannelEditor)
  const PALETTE = [
    "tray.full", "eye", "paperplane", "smallcircle.filled.circle", "checkmark.circle", "exclamationmark.circle", "flag", "star",
    "tag", "bookmark", "bolt", "flame", "person.2", "bubble.left", "shippingbox", "hammer",
    "ladybug", "curlybraces", "terminal", "wrench.adjustable", "arrow.triangle.branch", "clock", "calendar", "folder",
    "doc.text", "envelope", "lock", "key", "server.rack", "cpu", "leaf", "sparkles",
  ];

  function openChannelEditor(channelID) {
    openDialog({ title: "チャンネル設定", height: 440, onClose: () => closeChannelEditor(), content: inlineChannelEditor(channelID, () => closeChannelEditor()) });
  }

  function closeChannelEditor() {
    removeDialog();
    ctx.store.reloadConfigs();     // deleting a channel moves its queries: state.configs = QueryConfigStore().load()
    ctx.redraw();
  }

  function inlineChannelEditor(channelID, onDone) {
    const { store } = ctx;
    const channels = store.channelStore.load();
    const channel = channels.find((c) => c.id === channelID);
    if (!channel) return h("div", { class: "notfound" }, "チャンネルが見つかりません");
    const memberCount = store.queryStore.load().filter((q) => q.channelID === channelID).length;
    let choosing = false, destinationID = "";
    const destinations = () => channels.filter((c) => c.id !== channelID);

    // onChange(of: channels): save when it differs from the store and tell the parent (sidebar, menu bar)
    function changed() {
      if (JSON.stringify(channels) === JSON.stringify(store.channelStore.load())) return;
      store.channelStore.save(channels);
      store.reloadChannels();              // controller.reloadChannels()
      ctx.afterChannelsChanged();
    }
    const prop = (key) => ({ get: () => channel[key], set: (v) => { channel[key] = v; changed(); } });

    const grid = h("div", { class: "palette" });
    const cells = PALETTE.map((symbol) => {
      const b = h("button", { type: "button", class: "pal", title: symbol, html: ctx.sf(symbol, 13) });
      b.addEventListener("click", () => { channel.symbolName = symbol; paintPalette(); changed(); });
      grid.append(b);
      return b;
    });
    const paintPalette = () => cells.forEach((b, i) => b.classList.toggle("sel", PALETTE[i] === channel.symbolName));
    paintPalette();

    const toggleRow = (label, key) => frow(flabel(label), toggle({ ...prop(key), label }));
    const form = h("div", { class: "form" }, h("div", { class: "fsec" }, fcard(
      frow(flabel("名前"), textField(prop("name"))),
      h("div", { class: "frow top" }, flabel("アイコン"), grid),
      toggleRow("メニューバーに表示", "showsInMenuBar"),
      toggleRow("新しくマッチしたら通知", "notifyOnNewMatch"),
      toggleRow("チェック失敗・回復で通知", "notifyOnCIChange"),
      toggleRow("承認・要修正で通知", "notifyOnReviewDecision"),
      toggleRow("新しいコメントで通知", "notifyOnNewComment"))));

    // onChange is skipped for a deletion: save and reflect before closing, moving the member queries first
    function deleteChannel() {
      const queries = store.queryStore.load();
      if (queries.some((q) => q.channelID === channelID)) {
        if (!destinationID) return;
        store.queryStore.save(store.reassigningChannel(queries, channelID, destinationID));
      }
      channels.splice(channels.indexOf(channel), 1);
      store.channelStore.save(channels);
      store.reloadChannels();
      ctx.afterChannelsChanged();
      onDone();
    }

    const footer = h("div", { class: "dfoot" });
    function renderFooter() {
      footer.replaceChildren();
      if (choosing) {
        const pick = popup({
          bordered: true, emptyLabel: "選択してください",
          options: () => [{ value: "", label: "選択してください" }, ...destinations().map((c) => ({ value: c.id, label: c.name }))],
          get: () => destinationID, set: (v) => { destinationID = v; renderFooter(); },
        });
        const move = h("button", { type: "button", class: "dbtn", disabled: !destinationID,
          title: destinationID ? "所属クエリを移動してから、このチャンネルを削除" : "移動先を選択すると削除できます" }, destructiveLabel("移動して削除", { emphasized: true }));
        move.addEventListener("click", deleteChannel);
        footer.append(
          h("span", { class: "dest-note" }, `クエリ${memberCount}件の移動先`), pick,
          h("span", { class: "spacer" }),
          button("キャンセル", () => { choosing = false; destinationID = ""; renderFooter(); }, { attrs: { "data-cancel": "" } }), move);
      } else {
        if (memberCount === 0) footer.append(deleteConfirmButton({ help: "このチャンネルを削除", onConfirm: deleteChannel }));
        else {
          const del = h("button", { type: "button", class: "dbtn", disabled: destinations().length === 0,
            title: destinations().length === 0 ? "所属クエリの移動先にできるチャンネルがないため削除できません" : "このチャンネルを削除(所属クエリは移動先を選択して移動します)" },
            destructiveLabel("削除..."));
          del.addEventListener("click", () => { choosing = true; renderFooter(); });
          footer.append(del);
        }
        footer.append(h("span", { class: "spacer" }), button("完了", onDone, { default: true }));
      }
    }
    renderFooter();
    return h("div", { class: "ceditor" }, form, footer);
  }

  // ------------------------------------------------------------------ settings pane (PanelView.settingsPane + GeneralSettingsView)
  const POLL = [{ value: 30, label: "30秒" }, { value: 60, label: "1分" }, { value: 300, label: "5分" }];

  function renderSettings() {
    const { store } = ctx;
    const pane = $("settings-pane");
    const scrollTop = pane.querySelector(".form")?.scrollTop ?? 0;
    let hosts = store.hostStore.load();
    let launchAtLogin = false;
    let addingHost = false, newHostname = "";
    const form = h("div", { class: "form settings-form" });

    const hostsChanged = () => { store.hostStore.save(hosts); hosts = store.hostStore.load(); };

    function normalizedNewHostname() {
      let name = newHostname.trim().toLowerCase();
      const at = name.indexOf("://");
      if (at >= 0) name = name.slice(at + 3);
      name = name.split("/").filter(Boolean)[0] ?? "";
      if (!store.isValidHostname(name) || hosts.some((x) => x.hostname === name)) return null;
      return name;
    }

    function hostRows(host) {
      const isDotCom = host.id === store.DOT_COM_HOST_ID;
      const trash = h("button", { type: "button", class: "trash", title: "このホストを削除(参照中のクエリはエラー表示になります)", html: ctx.sf("trash", 12) });
      trash.addEventListener("click", () => { hosts = hosts.filter((x) => x.id !== host.id); hostsChanged(); draw(); });
      const popRow = h("div", { class: "frow indent" }, flabel("ポーリング間隔"), popup({
          options: () => POLL, get: () => host.pollInterval,
          set: (v) => { host.pollInterval = v; hostsChanged(); },
        }));
      // 37.5 pt rows land on the pixel grid as 38, 37, 38, ... down the card
      popRow.style.minHeight = `${hosts.indexOf(host) % 2 ? 37 : 38}px`;
      return [
        h("div", { class: "frow host-title" }, h("span", { class: "hostname" }, host.hostname),
          isDotCom ? h("span", { class: "cap3" }, "デフォルト") : null, h("span", { class: "spacer" }), isDotCom ? null : trash),
        popRow,
      ];
    }

    function addHostRow() {
      if (!addingHost) {
        const b = h("button", { type: "button", class: "addhost" }, h("span", { class: "plus", html: ctx.sf("plus", 13) }), "ホストを追加");
        b.addEventListener("click", () => { addingHost = true; draw(); });
        return h("div", { class: "frow" }, b);
      }
      const add = () => {
        const name = normalizedNewHostname();
        if (!name) return;
        hosts.push({ id: store.newUUID(), hostname: name, pollInterval: 60 });
        hostsChanged(); newHostname = ""; addingHost = false; draw();
      };
      const field = textField({ get: () => newHostname, set: (v) => { newHostname = v; addBtn.disabled = !normalizedNewHostname(); }, prompt: "ホスト名(例: ghes.example.com)", onSubmit: add });
      field.classList.add("left");
      const addBtn = button("追加", add);
      addBtn.disabled = !normalizedNewHostname();
      const cancel = button("キャンセル", () => { newHostname = ""; addingHost = false; draw(); }, { attrs: { "data-cancel": "" } });
      requestAnimationFrame(() => field.focus());
      return h("div", { class: "frow addrow" }, field, addBtn, cancel);
    }

    function draw() {
      // KeyboardShortcuts.Recorder in its empty state (rendered, not functional in the spike)
      const recorder = h("div", { class: "recorder", title: "(試作ではショートカットを記録しません)" }, "Record Shortcut");
      form.replaceChildren(
        h("div", { class: "fsec" }, fcard(
          frow(flabel("ログイン時に自動起動"), toggle({ get: () => launchAtLogin, set: (v) => { launchAtLogin = v; }, label: "ログイン時に自動起動" })),
          frow(flabel("パネルの表示/非表示"), recorder))),
        h("div", { class: "fsec" },
          h("div", { class: "fhead" }, "APIホスト"),
          fcard(...hosts.flatMap(hostRows), addHostRow()),
          h("div", { class: "ffoot" }, "追加したホストはクエリの編集画面で選択できます。ホストを利用するには、gh auth login --hostname <ホスト名> でトークンを取得してください")),
        h("div", { class: "fsec" },
          h("div", { class: "fhead" }, "チャンネルとクエリ"),
          fcard(frow(flabel("設定ファイル(YAML)"), h("span", { class: "spacer" }),
            button("書き出す…", () => {}, { attrs: { title: "(試作ではファイルを書き出しません)" } }),
            button("読み込む…", () => {}, { attrs: { title: "(試作ではファイルを読み込みません)" } }))),
          h("div", { class: "ffoot" }, "チャンネルとクエリの設定をYAMLファイルに書き出し、バックアップや別のMacへの移行に利用できます。読み込むと現在のチャンネルとクエリはすべて置き換えられます(APIホストは保持され、ファイルで参照されている未登録のホストのみ追加されます)")));
    }
    draw();
    const back = h("button", { type: "button", class: "ibtn s24", title: "監視画面に戻る", "data-action": "toggle-settings", html: ctx.sf("chevron.left", 12) });
    pane.replaceChildren(
      h("div", { class: "settings-head" }, back, h("span", { class: "gear", html: ctx.sf("gearshape", 12) }), h("span", { class: "f-heading c2" }, "設定"), h("span", { class: "spacer" })),
      form);
    form.scrollTop = scrollTop;
    return form;
  }

  // ------------------------------------------------------------------ sidebar actions (PanelView.addChannel / addQuery)
  function addChannel() {
    const { store } = ctx;
    const channels = store.channelStore.load();
    const created = { id: store.newUUID(), name: "新しいチャンネル", symbolName: "tray.full", showsInMenuBar: true,
      notifyOnNewMatch: false, notifyOnCIChange: false, notifyOnReviewDecision: false, notifyOnNewComment: false };
    channels.push(created);
    store.channelStore.save(channels);
    store.reloadChannels();
    ctx.afterChannelsChanged();
    openChannelEditor(created.id);
  }

  function addQuery(channelID) {
    const { store } = ctx;
    const queries = store.queryStore.load();
    if (queries.length >= store.maxQueries) return;
    const created = { id: store.newUUID(), name: "新しいクエリ", searchQuery: buildQuery(defaultForm()), hostID: null, channelID };
    queries.push(created);
    store.setConfigs(queries);           // QueryConfigStore().save(queries); state.configs = queries
    ctx.redraw();
    openQueryEditor(created.id);
  }

  // ------------------------------------------------------------------ keyboard (cancelAction / defaultAction)
  /** Esc and Return as the dialog's buttons take them. Returns true when the key was used. */
  function handleKey(e) {
    if (openMenuState) return false;
    if (dialogState) {
      if (e.key === "Escape") { dialogState.onClose(); return true; }
      if (e.key === "Enter" && !e.isComposing) {
        const def = dialogState.dlg.querySelector(".pbtn.default");
        if (def && !(e.target.closest && e.target.closest("button:not(.pbtn.default)"))) { def.click(); return true; }
      }
      return false;
    }
    return false;
  }

  window.PatrolEditors = {
    init(c) { ctx = c; },
    openChannelEditor, openQueryEditor, addChannel, addQuery, renderSettings,
    hasDialog: () => !!dialogState,
    placeDialog, handleKey, closeMenu, parseQuery, buildQuery,
  };
})();
