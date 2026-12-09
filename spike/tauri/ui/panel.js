// The Patrol panel UI (PanelView / SidebarView / FeedView / ItemRows / CheckViews / ActivityView / ChannelBar),
// reproduced in DOM. The editors, the dialog and the settings pane they lead to are in editors.js. Drag-reorder and
// context menus are not implemented; buttons that lead there render and do nothing.
(function () {
  "use strict";
  const { createStore, Metrics } = window.PatrolModel;
  const { relativeTime, dayBucket } = window.PatrolFormat;
  const Editors = window.PatrolEditors;
  const tauri = window.__TAURI__ ?? null;
  const invoke = tauri ? tauri.core.invoke : null;

  let store;
  let dragBase = null;

  // ------------------------------------------------------------------ helpers
  const esc = (s) => String(s).replace(/[&<>"']/g, (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;", "'": "&#39;" })[c]);
  /** SF Symbol mask element; class names come from scripts/render-symbols.swift (symbols/symbols.css). */
  const sf = (name, size, weight = "regular") => `<i class="sf sf-${name.replace(/\./g, "-")}_${size}_${weight}"></i>`;
  const $ = (id) => document.getElementById(id);

  function openUrl(url) {
    if (invoke) invoke("open_url", { url }).catch(() => {});
    else window.open(url, "_blank");
  }
  const link = (url, cls, text) => `<a class="link ${cls}" data-url="${esc(url)}">${esc(text)}</a>`;

  // ------------------------------------------------------------------ sidebar
  function renderSidebar() {
    const { state } = store;
    const selectedID = store.effectiveSelectedChannelID();
    $("sb-list").innerHTML = store.channelGroups().map((group) => {
      const ch = group.channel;
      const isSelected = ch && ch.id === selectedID;
      const key = ch ? ch.id : "unaffiliated";
      const collapsed = state.collapsedChannels.has(key);
      const canAdd = store.state.configs.length < 10;
      const icon = sf(ch ? ch.symbolName : "questionmark.circle.dashed", 12);
      const row = `
        <div class="sb-row sb-channel${isSelected ? " selected" : ""}${collapsed ? " collapsed" : ""}" data-action="select-channel" data-id="${esc(ch ? ch.id : "")}">
          <span class="ch-icon">${icon}</span>
          <span class="ch-name nowrap">${esc(ch ? ch.name : "不明なチャンネル")}</span>
          <span class="spacer"></span>
          ${ch ? `<button class="hover-only sb-btn" data-action="edit-channel" data-id="${esc(ch.id)}" title="チャンネル設定">${sf("gearshape", 12)}</button>` : ""}
          ${ch && canAdd ? `<button class="hover-only sb-btn" data-action="add-query" data-id="${esc(ch.id)}" title="このチャンネルにクエリを追加">${sf("plus", 12, "medium")}</button>` : ""}
          <button class="sb-btn sb-chevron ${collapsed ? "shown" : "hover-only"}" data-action="toggle-channel" data-id="${esc(key)}" title="${collapsed ? "クエリを表示" : "クエリを隠す"}">${sf("chevron.left", 10, "semibold")}</button>
        </div>`;
      const queries = collapsed ? "" : `<div class="group-queries"><div class="rail"></div>${group.configs.map((config) => {
        const count = store.items(config.id).length;
        const issue = store.hostIssueMessage(config);
        return `
          <div class="sb-row sb-q f-sidebar${isSelected ? " in-selected" : ""}" data-action="jump-query" data-id="${esc(config.id)}" data-channel="${esc(config.channelID)}">
            <span class="name ellipsis" title="${esc(config.name)}">${esc(config.name)}</span>
            ${issue ? `<span class="host-issue" title="${esc(issue)}">${sf("exclamationmark.triangle", 10)}</span>` : ""}
            <span class="spacer" style="min-width:4px"></span>
            <button class="hover-only sb-btn" data-action="edit-query" data-id="${esc(config.id)}" title="クエリ設定">${sf("gearshape", 12)}</button>
            ${count > 0 ? `<span class="count f-strong tnum">${count}</span>` : ""}
          </div>`;
      }).join("")}</div>`;
      return `<div class="group${isSelected ? " selected" : ""}">${row}${queries}</div>`;
    }).join("");

    // StatusCard: only for non-ok states (Patrol keeps "ok" while only some hosts fail)
    const card = {
      authError: { symbol: "exclamationmark.triangle.fill", tint: "var(--critical)", msg: "認証エラー" },
      rateLimited: { symbol: "clock", tint: "var(--caution)", msg: "レート制限中" },
      networkError: { symbol: "wifi.slash", tint: "var(--text-2)", msg: "オフラインのため、前回の取得結果を表示しています" },
    }[state.status];
    $("sb-status").innerHTML = card
      ? `<div class="status-card" style="background: color-mix(in srgb, ${card.tint} 10%, transparent)">${`<span style="color:${card.tint}">${sf(card.symbol, 12)}</span>`}<span class="msg f-annotation">${esc(card.msg)}</span></div>`
      : "";
    snapText();
  }

  // ------------------------------------------------------------------ feed
  const ciGlyph = (pr) => {
    switch (pr.ciState) {
      case "FAILURE": case "ERROR": return { name: "xmark.circle.fill", cls: "critical" };
      case "SUCCESS": return { name: "checkmark.circle", cls: "" };
      case "PENDING": case "EXPECTED": return { name: "circle.dotted", cls: "" };
      default: return { name: "circle", cls: "nr" };
    }
  };

  function labelChips(labels) {
    if (!labels.length) return "";
    const MAX = 4;
    const chips = labels.slice(0, MAX).map((l) => {
      const hex = /^[0-9a-fA-F]{6}$/.test(l.colorHex) ? `#${l.colorHex}` : "var(--gray)";
      return `<span class="chip f-strong"><span class="dot" style="background:${hex}"></span><span class="nm">${esc(l.name)}</span></span>`;
    }).join("");
    const more = labels.length > MAX ? `<span class="more f-strong tnum">+${labels.length - MAX}</span>` : "";
    return `<span class="chips">${chips}${more}</span>`;
  }

  function reviewerStack(reviewers) {
    const MAX = 4;
    const avatars = reviewers.slice(0, MAX).map((r) => `
      <span class="av ${esc(r.state)}" title="${esc(r.login)}(${{ requested: "レビュー待ち", approved: "承認済み", changesRequested: "要修正", commented: "コメント済み" }[r.state]})">
        ${r.avatarURL ? `<img src="${esc(r.avatarURL)}" alt="" referrerpolicy="no-referrer" draggable="false" onerror="this.remove()">` : ""}
        <i class="edge"></i><i class="edge-hover"></i><i class="ring"></i>
      </span>`).join("");
    const more = reviewers.length > MAX ? `<span class="plus-n f-strong tnum">+${reviewers.length - MAX}</span>` : "";
    return `<span class="reviewers">${avatars}${more}</span>`;
  }

  function checkSummary(checks) {
    const order = [["failure", "xmark"], ["pending", "circle.dotted"], ["cancelled", "stop.circle"], ["success", "checkmark"], ["skipped", "minus.circle"]];
    const segs = order.map(([state, symbol]) => {
      const n = checks.filter((c) => c.state === state).length;
      return n ? `<span class="seg">${sf(symbol, 9, "medium")}<span class="f-strong tnum">${n}</span></span>` : "";
    }).join("");
    return `<span class="csum">${segs}</span>`;
  }

  function checkList(pr) {
    const groups = [];
    for (const c of pr.checks) {
      const last = groups[groups.length - 1];
      if (last && last[0].state === c.state) last.push(c); else groups.push([c]);
    }
    const stateLabel = { success: "Success", failure: "Failure", pending: "Pending", skipped: "Skipped", cancelled: "Cancelled" };
    const symbol = { success: "checkmark.circle", failure: "xmark.circle.fill", pending: "circle.dotted", skipped: "minus.circle", cancelled: "stop.circle" };
    const open = '<span class="out">' + sf("arrow.up.right", 10, "semibold") + "</span>";
    const body = groups.map((g) => `
      <div class="check-group">
        <div class="check-group-title f-ann-heading">${stateLabel[g[0].state]}</div>
        <div>${g.map((c) => {
          const inner = `<span class="st ${c.state}">${sf(symbol[c.state], 12)}</span><span class="nm f-support" data-mid="${esc(c.name)}">${esc(c.name)}</span><span class="spacer"></span>`;
          return c.url
            ? `<a class="check-row" data-url="${esc(c.url)}" title="ジョブの結果をブラウザで開く">${inner}${open}</a>`
            : `<div class="check-row">${inner}</div>`;
        }).join("")}</div>
      </div>`).join("");
    const more = pr.checksTotalCount > pr.checks.length
      ? `<a class="check-row" data-url="${esc(pr.url + "/checks")}"><span class="pad14"></span><span class="f-support">残り${pr.checksTotalCount - pr.checks.length}件をGitHubで表示</span><span class="spacer"></span>${open}</a>`
      : "";
    return `<div class="check-list-wrap"><div class="check-list">${body}${more}</div></div>`;
  }

  function prRow(pr) {
    const hasChecks = pr.checks.length > 0;
    const expanded = store.state.expandedChecks.has(pr.id);
    const g = ciGlyph(pr);
    const glyph = hasChecks
      ? `<span class="off-hover">${sf(g.name, 14)}</span><span class="on-hover" style="color:var(--text-2)">${sf(expanded ? "chevron.down" : "chevron.right", 14)}</span>`
      : sf(g.name, 14);
    return `
      <div class="item${hasChecks ? " has-checks" : ""}" id="item-${esc(pr.id)}">
        <div class="item-inner">
          <div class="heading" data-action="${hasChecks ? "toggle-checks" : "noop"}" data-id="${esc(pr.id)}">
            <span class="glyph ${g.cls}">${glyph}</span>
            <div class="body">
              <div class="line1">
                <span class="title-wrap f-row-title${pr.isDraft ? " dim" : ""}">${link(pr.url, "", pr.title)}</span>
                <span class="spacer"></span>
                ${pr.reviewers.length ? reviewerStack(pr.reviewers) : ""}
              </div>
              <div class="meta">
                ${link(pr.url, "repo f-annotation", `${pr.repository}#${pr.number}`)}
                ${pr.isDraft ? '<span class="f-annotation c2">Draft</span>' : ""}
                ${labelChips(pr.labels)}
                <span class="spacer"></span>
                ${hasChecks ? checkSummary(pr.checks) : ""}
              </div>
            </div>
          </div>
          ${expanded && hasChecks ? checkList(pr) : ""}
        </div>
      </div>`;
  }

  function issueRow(issue) {
    return `
      <div class="item" id="item-${esc(issue.id)}">
        <div class="heading">
          <span class="glyph">${sf("smallcircle.filled.circle", 14)}</span>
          <div class="body">
            <span class="title-block f-row-title">${link(issue.url, "", issue.title)}</span>
            <div class="meta">
              ${link(issue.url, "repo f-annotation", `${issue.repository}#${issue.number}`)}
              ${labelChips(issue.labels)}
            </div>
          </div>
        </div>
      </div>`;
  }

  function queryGroup(config) {
    const { state } = store;
    const snap = store.querySnapshot(config.id);
    const items = snap?.items ?? [];
    const collapsed = state.collapsedQueries.has(config.id);
    const failCount = items.filter((i) => i.type === "pullRequest" && store.isCIFailing(i.value)).length;
    const err = snap?.errorMessage
      ? `<div class="q-error f-annotation" style="color:${store.isHostIssue(config) ? "var(--text-3)" : "var(--critical)"}">${esc(snap.errorMessage)}</div>`
      : "";
    const rows = collapsed ? "" : items.map((i) => (i.type === "pullRequest" ? prRow(i.value) : issueRow(i.value))).join("");
    return `
      <div class="q-group" id="q-${esc(config.id)}">
        <div class="q-header${collapsed ? " collapsed" : ""}" data-action="toggle-query" data-id="${esc(config.id)}">
          <span class="glyph-col">${sf("chevron.right", 11, "semibold")}</span>
          <span class="f-heading c1 nowrap">${esc(config.name)}</span>
          <span class="badge f-strong tnum">${items.length}</span>
          ${failCount > 0 ? `<button class="badge fail f-strong tnum" data-action="jump-failure" data-id="${esc(config.id)}" title="チェック失敗中のPRへ移動">${sf("xmark", 12, "medium")}${failCount}</button>` : ""}
          <span class="rule"></span>
        </div>
        ${err}${rows}
      </div>`;
  }

  function renderFeedHeader() {
    const { state } = store;
    const channel = state.channels.find((c) => c.id === store.effectiveSelectedChannelID());
    const sum = store.channelSummary();
    $("feed-header").innerHTML = `
      <span style="color:var(--text-2);display:flex">${sf(channel?.symbolName ?? "tray.full", 13)}</span>
      <span class="f-channel-title c1 ellipsis">${esc(channel?.name ?? "—")}</span>
      <span class="f-annotation tnum c3 nowrap">${sum.queries}クエリ · ${sum.items}件</span>
      <span class="spacer" style="min-width:4px"></span>
      ${state.activityVisible ? "" : `<button class="ibtn s22 toggle" data-action="toggle-activity" title="アクティビティを表示">${sf("list.bullet.rectangle", 13)}</button>`}`;
  }

  function renderFeedBody() {
    const configs = store.queryConfigs(store.effectiveSelectedChannelID());
    $("feed-body").innerHTML = configs.length
      ? configs.map(queryGroup).join("")
      : `<div class="empty-feed f-annotation">${store.state.channels.length ? "クエリがありません(チャンネル行の+で追加できます)" : "チャンネルがありません(サイドバー上部の+で追加できます)"}</div>`;
    snapText(); truncateMiddle(); pushOut();
  }

  // ------------------------------------------------------------------ activity
  const kindLabel = (e) => ({ newMatch: "追加", ciFailed: "チェック失敗", ciRecovered: "チェック回復", reviewApproved: "承認", changesRequested: "修正リクエスト", newComment: "新しいコメント" }[e.kind] ?? "通知");
  const kindDetail = (e) => {
    if (e.kind === "reviewApproved" || e.kind === "changesRequested") return e.approvedBy ? `@${e.approvedBy}` : null;
    if (e.kind === "ciFailed") return e.failedCheckCount != null ? `${e.failedCheckCount}件` : null;
    if (e.kind === "newComment") return e.commentAuthor ? `@${e.commentAuthor}` : null;
    return null;
  };
  const eventGlyph = (e) => ({
    newMatch: ["plus.circle", ""], ciFailed: ["xmark.circle.fill", "critical"], ciRecovered: ["checkmark.circle", ""],
    reviewApproved: ["checkmark.seal", "positive"], changesRequested: ["exclamationmark.bubble", "caution"], newComment: ["bubble.left", ""],
  }[e.kind] ?? ["bell", ""]);

  // Layout box height of each 14pt event glyph (render-symbols.swift). SwiftUI baseline-aligns glyph and text in
  // the first line, so a taller glyph pushes the title down: line height = 14 + max(3, h - 13).
  const GLYPH_H = { "plus.circle": 16, "xmark.circle.fill": 16, "checkmark.circle": 16, "checkmark.seal": 18, "exclamationmark.bubble": 17, "bubble.left": 17 };
  // Baseline of the glyph measured from the top of its box (the text baseline is 12 below the line top).
  const GLYPH_BASELINE = { "checkmark.seal": 14 };

  function activityRow(e, nowMs) {
    const [glyph, cls] = eventGlyph(e);
    const textTop = (GLYPH_BASELINE[glyph] ?? 13) - 11;
    const line1 = Math.max(textTop + 15, 1 + (GLYPH_H[glyph] ?? 16));
    const detail = kindDetail(e);
    const repoLabel = e.number != null ? `${e.repository}#${e.number}` : e.repository;
    const excerpt = e.commentExcerpt
      ? `<div class="excerpt f-annotation">${esc((e.commentAuthor ? `${e.commentAuthor}: ` : "") + firstLine(e.commentExcerpt))}</div>`
      : "";
    return `
      <div class="item">
        <div style="display:flex;flex-direction:column;gap:3px">
          <div class="a-line1" style="height:${line1}px">
            <span class="a-glyph ${cls}">${sf(glyph, 14)}</span>
            <span class="a-kind" style="margin-top:${textTop}px"><span class="label f-strong">${kindLabel(e)}</span>${detail ? `<span class="detail f-annotation">${esc(detail)}</span>` : ""}</span>
            <span class="spacer" style="min-width:6px"></span>
            <span class="a-time f-annotation" style="margin-top:${textTop}px" data-t="${e.occurredAtMs}">${relativeTime(e.occurredAtMs, nowMs)}</span>
          </div>
          <div class="a-rest">
            <span class="title-block f-row-title">${link(e.url, "", e.title)}</span>
            ${excerpt}
            <div class="repo-line">${link(e.url, "repo f-annotation", repoLabel)}</div>
          </div>
        </div>
      </div>`;
  }

  function renderActivity() {
    const { state } = store;
    const col = $("activity-col");
    col.hidden = !state.activityVisible;
    $("pane-divider").hidden = !state.activityVisible;
    if (!state.activityVisible) return;
    const unread = store.timelineEntries(false);
    const archived = store.timelineEntries(true);
    const entries = state.tab === "unread" ? unread : archived;
    const showsTitle = state.activityW - 28 >= 290;
    const canArchive = state.tab === "unread" && unread.length > 0;
    const tab = (id, title, n) => `<button class="tab f-strong${state.tab === id ? " sel" : ""}" data-action="tab" data-id="${id}"><span class="t">${title}</span><span class="n tnum">${n}</span></button>`;
    $("act-header").innerHTML = `
      ${showsTitle ? '<span class="tabs-title f-heading">アクティビティ</span><span class="spacer" style="min-width:8px"></span>' : ""}
      ${tab("unread", "未読", unread.length)}${tab("archived", "アーカイブ", archived.length)}
      ${showsTitle ? "" : '<span class="spacer" style="min-width:8px"></span>'}
      <button class="ibtn s22 row-btn archive-btn${canArchive ? " can" : ""}" data-action="noop" title="このチャンネルの未読をすべてアーカイブ">${sf("archivebox", 12, "medium")}</button>
      <button class="ibtn s22 toggle" data-action="toggle-activity" title="アクティビティを隠す">${sf("chevron.left.2", 13)}</button>`;
    const nowMs = store.now();
    let html = "";
    if (!entries.length) html = '<div class="empty-activity f-support">なし</div>';
    else {
      let lastLabel = null;
      for (const e of entries) {
        const label = dayBucket(e.occurredAtMs, nowMs);
        if (label !== lastLabel) {
          html += `<div class="day-header"><span class="f-heading c1 nowrap">${esc(label)}</span><span class="rule"></span></div>`;
          lastLabel = label;
        }
        html += activityRow(e, nowMs);
      }
    }
    $("act-body").innerHTML = html;
    snapText(); pushOut();
  }

  /** Re-evaluates only the relative times. The Swift app formats them when the row renders
   *  (Text(date, format: .relative)), so its strings go stale while nothing else changes. */
  function tickTimes() {
    const nowMs = store.now();
    document.querySelectorAll(".a-time[data-t]").forEach((el) => {
      const text = relativeTime(Number(el.dataset.t), nowMs);
      if (el.textContent !== text) el.textContent = text;
    });
  }

  // ------------------------------------------------------------------ text widths
  // SwiftUI sizes a Text to a whole number of device pixels (rounded up), so neighbours in an HStack sit on
  // that grid; WebKit keeps fractional widths. Round the single-line text items up the same way.
  const SNAP = ".repo, .badge, .chip .nm, .more, .plus-n, .csum .seg, .count, .a-time, .a-kind .label, .tab .t, .tab .n, .tabs-title, .ch-name, .f-channel-title, #feed-header .tnum, .f-heading, .sb-header .f-sidebar, .nav-row .f-sidebar";
  function snapText() {
    const dpr = window.devicePixelRatio || 1;
    const els = [...document.querySelectorAll(SNAP)];
    els.forEach((el) => { el.style.minWidth = ""; });
    const widths = els.map((el) => el.getBoundingClientRect().width);
    els.forEach((el, i) => {
      const w = Math.ceil(widths[i] * dpr - 0.01) / dpr;
      if (w > widths[i] + 0.001) el.style.minWidth = `${w}px`;
    });
  }

  // Core Text's standard line-break strategy includes pushOut: a two-line title never ends with a lone
  // character (or a lone Latin word) on its second line; the unit before it moves down too. WebKit has no
  // equivalent (text-wrap: pretty rebalances whole lines instead), so the last two units are kept together.
  function pushOut() {
    const range = document.createRange();
    document.querySelectorAll(".title-wrap > a, .title-block > a").forEach((a) => {
      const text = (a.dataset.text ??= a.textContent);
      a.textContent = text;
      const node = a.firstChild, n = text.length;
      if (!node || n < 3) return;
      const top = (i) => { range.setStart(node, i); range.setEnd(node, i + 1); return range.getBoundingClientRect().top; };
      const lineH = parseFloat(getComputedStyle(a).lineHeight) || 17;
      const last = top(n - 1);
      if (Math.round((last - top(0)) / lineH) !== 1) return; // only a title that ends on its second line
      let start = n - 1;
      while (start > 0 && Math.abs(top(start - 1) - last) < 1) start--;
      const tail = text.slice(start);
      const latinWord = /^[\x21-\x7e]+$/.test(tail);
      if (tail.length > 1 && !latinWord) return;
      let from = start - 1;
      if (latinWord) { while (from > 0 && text[from] === " ") from--; while (from > 0 && text[from - 1] !== " ") from--; }
      a.innerHTML = `${esc(text.slice(0, from))}<span style="white-space:nowrap">${esc(text.slice(from))}</span>`;
    });
  }

  // ------------------------------------------------------------------ middle truncation (Text.truncationMode(.middle))
  let measureCtx = null;
  // Text(...).truncationMode(.middle): keep the head and the tail around "…". Measured in the DOM, because a
  // canvas cannot resolve the system-ui font and measures too wide.
  // Text(...).lineLimit(1) shows only the first line of a multi-line string, ending it with "…".
  function firstLine(text) {
    const [line, ...rest] = text.split(/\r?\n/);
    return rest.length ? `${line}…` : line;
  }

  function truncateMiddle() {
    document.querySelectorAll(".check-row .nm[data-mid]").forEach((el) => {
      const full = el.dataset.mid;
      const show = (k) => {
        const head = Math.ceil(k / 2), tail = Math.floor(k / 2);
        el.textContent = k >= full.length ? full : full.slice(0, head) + "…" + full.slice(full.length - tail);
        return el.scrollWidth <= el.clientWidth;
      };
      if (show(full.length) || !el.clientWidth) return;
      let lo = 0, hi = full.length - 1;
      while (lo < hi) { const mid = (lo + hi + 1) >> 1; if (show(mid)) lo = mid; else hi = mid - 1; }
      show(lo);
    });
  }

  // ------------------------------------------------------------------ layout + window size (PanelView.derivedPanelWidth)
  const derivedPanelWidth = () => {
    const s = store.state;
    return s.sidebarW + Metrics.cardInset + s.feedW + (s.activityVisible ? 1 + s.activityW : 0) + Metrics.cardInset;
  };
  let lastSize = "";
  function applyLayout() {
    const s = store.state;
    const root = document.documentElement.style;
    root.setProperty("--sidebar-w", `${s.sidebarW}px`);
    root.setProperty("--feed-w", `${s.feedW}px`);
    root.setProperty("--activity-w", `${s.activityW}px`);
    root.setProperty("--activity-extra", s.activityVisible ? `${1 + s.activityW}px` : "0px");
    const w = derivedPanelWidth();
    window.PatrolEditors?.placeDialog();
    const key = `${w}x${Metrics.contentHeight}`;
    if (invoke && key !== lastSize) {
      lastSize = key;
      invoke("resize_panel", { width: w, height: Metrics.contentHeight }).catch(() => {});
    }
  }

  // ------------------------------------------------------------------ resize handles (PaneResizeHandle + PanelView.resize*)
  const clamp = (v, lo, hi) => Math.min(Math.max(v, lo), Math.max(lo, hi));
  const resizers = {
    sidebar(dx) {
      const s = store.state;
      const base = (dragBase ??= [s.sidebarW, s.feedW]);
      const delta = clamp(Math.round(dx), Metrics.sidebarWidthRange[0] - base[0],
        Math.min(Metrics.sidebarWidthRange[1] - base[0], base[1] - Metrics.feedMinWidth));
      s.sidebarW = base[0] + delta; s.feedW = base[1] - delta;
    },
    activity(dx) {
      const s = store.state;
      const base = (dragBase ??= [s.feedW, s.activityW]);
      const delta = clamp(Math.round(dx),
        Math.max(Metrics.feedMinWidth - base[0], base[1] - Metrics.activityWidthRange[1]),
        base[1] - Metrics.activityWidthRange[0]);
      s.feedW = base[0] + delta; s.activityW = base[1] - delta;
    },
    feed(dx) {
      const s = store.state;
      const base = (dragBase ??= [s.feedW, 0]);
      const others = derivedPanelWidth() - s.feedW;
      s.feedW = clamp(base[0] + Math.round(dx), Metrics.feedMinWidth, Metrics.maxPanelWidth - others);
    },
  };
  function bindHandle(el, resize, sign = 1) {
    el.addEventListener("pointerdown", (e) => {
      if (e.button !== 0) return;
      e.preventDefault();
      const startX = e.screenX;
      dragBase = null;
      el.setPointerCapture(e.pointerId);
      const move = (ev) => {
        resize(sign * (ev.screenX - startX));
        applyLayout(); renderChrome(); truncateMiddle();
      };
      const up = () => {
        dragBase = null;
        el.removeEventListener("pointermove", move);
        el.removeEventListener("pointerup", up);
        el.removeEventListener("pointercancel", up);
      };
      el.addEventListener("pointermove", move);
      el.addEventListener("pointerup", up);
      el.addEventListener("pointercancel", up);
    });
  }

  // ------------------------------------------------------------------ interactions
  function scrollToElement(scroller, el) {
    if (!el) return;
    const top = el.getBoundingClientRect().top - scroller.getBoundingClientRect().top + scroller.scrollTop;
    scroller.scrollTo({ top, behavior: "smooth" });
  }

  function onClick(e) {
    const anchor = e.target.closest("[data-url]");
    if (anchor) { e.stopPropagation(); openUrl(anchor.dataset.url); return; }
    const t = e.target.closest("[data-action]");
    if (!t) return;
    const { state } = store;
    const id = t.dataset.id;
    switch (t.dataset.action) {
      case "select-channel":
        if (!id) return;
        store.setSelectedChannel(id);
        renderAll();
        $("feed-scroll").scrollTop = 0; $("act-scroll").scrollTop = 0;
        break;
      case "toggle-channel":
        e.stopPropagation();
        if (!state.collapsedChannels.delete(id)) state.collapsedChannels.add(id);
        renderSidebar();
        break;
      case "add-channel": Editors.addChannel(); break;
      case "edit-channel": e.stopPropagation(); Editors.openChannelEditor(id); break;
      case "add-query": e.stopPropagation(); Editors.addQuery(id); break;
      case "edit-query": e.stopPropagation(); Editors.openQueryEditor(id); break;
      case "toggle-settings": setScreen(state.screen === "settings" ? "main" : "settings"); break;
      case "jump-query": {
        if (state.screen !== "main") setScreen("main");
        if (t.dataset.channel !== store.effectiveSelectedChannelID() && state.channels.some((c) => c.id === t.dataset.channel)) {
          store.setSelectedChannel(t.dataset.channel);
          renderAll();
        }
        state.collapsedQueries.delete(id);
        renderFeedBody();
        scrollToElement($("feed-scroll"), $(`q-${id}`));
        break;
      }
      case "toggle-query":
        if (!state.collapsedQueries.delete(id)) state.collapsedQueries.add(id);
        renderFeedBody();
        break;
      case "jump-failure": {
        e.stopPropagation();
        state.collapsedQueries.delete(id);
        renderFeedBody();
        const failing = store.items(id).find((i) => i.type === "pullRequest" && store.isCIFailing(i.value));
        if (failing) scrollToElement($("feed-scroll"), $(`item-${failing.value.id}`));
        break;
      }
      case "toggle-checks":
        if (!state.expandedChecks.delete(id)) state.expandedChecks.add(id);
        renderFeedBody();
        break;
      case "toggle-activity":
        state.activityVisible = !state.activityVisible;
        applyLayout(); renderChrome();
        break;
      case "tab":
        state.tab = id; renderActivity();
        break;
      default: break;
    }
  }

  // ------------------------------------------------------------------ settings screen (PanelView.screen)
  /** `screen == .settings` replaces the card's feed and activity with the settings pane; the sidebar stays. */
  function setScreen(next) {
    const { state } = store;
    if (state.screen === next) return;
    state.screen = next;
    const settings = next === "settings";
    document.querySelector(".card").classList.toggle("settings", settings);
    $("settings-pane").hidden = !settings;
    $("nav-settings").classList.toggle("selected", settings);
    if (settings) {
      const form = Editors.renderSettings();
      attachThumb(form);
    } else {
      // FeedView is rebuilt when the card returns: expanded check lists and scroll positions are gone
      state.expandedChecks.clear();
      renderAll();
      $("feed-scroll").scrollTop = 0; $("act-scroll").scrollTop = 0;
    }
  }

  // ------------------------------------------------------------------ keys
  /** cancelAction: Esc closes the dialog, cancels adding a host, or leaves the settings pane, before it reaches the panel. */
  function onKey(e) {
    if (e.key === "Escape") {
      if (Editors.handleKey(e)) { e.stopImmediatePropagation(); e.preventDefault(); return; }
      if (store.state.screen === "settings" && !Editors.hasDialog()) {
        e.stopImmediatePropagation(); e.preventDefault();
        const cancel = $("settings-pane").querySelector("[data-cancel]");
        if (cancel) cancel.click(); else setScreen("main");
      }
    } else if (e.key === "Enter") {
      if (Editors.handleKey(e)) { e.preventDefault(); e.stopImmediatePropagation(); }
    }
  }

  // ------------------------------------------------------------------ boot
  function renderChrome() { renderFeedHeader(); renderActivity(); snapText(); pushOut(); }
  function renderAll() { renderSidebar(); renderFeedHeader(); renderFeedBody(); renderActivity(); applyLayout(); snapText(); truncateMiddle(); pushOut(); }

  async function loadFixture() {
    if (invoke) return invoke("fixture");
    const param = new URLSearchParams(location.search).get("fixture");
    const res = await fetch(param || "demo-fixture.json");
    if (!res.ok) throw new Error(`fixture: HTTP ${res.status}`);
    return res.json();
  }

  // WKWebView reserves a legacy scrollbar gutter (17px) even when macOS prefers overlay scrollers, which
  // the SwiftUI ScrollViews get. The native bars are hidden in CSS; this draws an overlay thumb that shows
  // while scrolling and fades out, like NSScroller's overlay style.
  function overlayScrollbars() {
    for (const el of document.querySelectorAll("#panel .scroll, #panel .sb-scroll")) attachThumb(el);
  }
  function attachThumb(el) {
    const host = el.parentElement;
    if (getComputedStyle(host).position === "static") host.style.position = "relative";
    const thumb = document.createElement("div");
    thumb.className = "overlay-thumb";
    host.appendChild(thumb);
    let timer;
    el.addEventListener("scroll", () => {
      const { scrollTop, scrollHeight, clientHeight } = el;
      if (el._quiet || scrollHeight <= clientHeight) return;
      const h = Math.max(18, (clientHeight * clientHeight) / scrollHeight - 4);
      const top = el.offsetTop + 2 + ((clientHeight - 4 - h) * scrollTop) / (scrollHeight - clientHeight);
      thumb.style.height = `${h}px`;
      thumb.style.top = `${top}px`;
      thumb.classList.add("on");
      clearTimeout(timer);
      timer = setTimeout(() => thumb.classList.remove("on"), 700);
    }, { passive: true });
  }

  // The tray shows Patrol's menu bar label, and a click on a channel's part selects that channel.
  let menuBarKey = "", menuBarSeq = 0;
  /** Draws the label and hands it to the tray. Called again whenever a channel or a query's channel changes
   *  (AppState.badgeSegments / hasCIFailure are derived from them); an unchanged label is not pushed again. */
  async function pushMenuBar() {
    const tauri = window.__TAURI__;
    if (!tauri) return;
    const selected = store.effectiveSelectedChannelID();
    const key = JSON.stringify([store.hasCIFailure(), store.badgeSegments(), selected]);
    if (key === menuBarKey) return;
    menuBarKey = key;
    const seq = ++menuBarSeq;
    try {
      const label = await window.renderMenuBarLabel(store);
      if (seq !== menuBarSeq) return; // a newer label is on its way
      await tauri.core.invoke("set_tray_label", { ...label, selected });
      tauri.core.invoke("ui_log", { msg: `menu bar font: ${label.font}` });
    } catch (err) {
      tauri.core.invoke("ui_log", { msg: `menu bar label failed: ${err}` });
    }
  }

  async function syncMenuBar() {
    const tauri = window.__TAURI__;
    if (!tauri) return;
    const select = store.setSelectedChannel;
    store.setSelectedChannel = (id) => {
      select(id);
      tauri.core.invoke("set_selected_channel", { id: store.effectiveSelectedChannelID() });
    };
    tauri.event.listen("select-channel", ({ payload: id }) => { select(id); renderAll(); });
    await pushMenuBar();
  }

  async function boot() {
    let fixture;
    try { fixture = await loadFixture(); }
    catch (err) { document.body.insertAdjacentHTML("afterbegin", `<pre style="padding:12px">${esc(err)}</pre>`); return; }
    if (typeof fixture === "string") fixture = JSON.parse(fixture);
    store = createStore(fixture);
    const params = new URLSearchParams(fixture._params ?? location.search);
    if (params.get("channel")) store.setSelectedChannel(params.get("channel"));
    if (params.get("expand")) params.get("expand").split(",").forEach((id) => store.state.expandedChecks.add(id));
    if (params.get("tab")) store.state.tab = params.get("tab");
    Editors.init({
      store, sf, attachThumb,
      redraw: () => { renderAll(); pushMenuBar(); },
      afterChannelsChanged: () => { renderAll(); pushMenuBar(); },
    });
    $("panel").addEventListener("click", onClick);
    document.addEventListener("keydown", onKey);
    bindHandle($("gutter"), resizers.sidebar);
    bindHandle($("divider-handle"), resizers.activity);
    bindHandle($("edge-l"), resizers.feed, -1);
    bindHandle($("edge-r"), resizers.feed, 1);
    renderAll();
    overlayScrollbars();
    // Debug entry points for the capture tools (PATROL_SPIKE_PARAMS / the query string): open an editor or the
    // settings pane at launch, the way Patrol's DEBUG notifications do (editChannel / editQuery).
    const byName = (list, name) => list.find((x) => x.name === name)?.id;
    if (params.get("open")) {
      const [kind, ...rest] = params.get("open").split(":"), name = rest.join(":");
      if (kind === "ch") Editors.openChannelEditor(byName(store.state.channels, name));
      if (kind === "q") Editors.openQueryEditor(byName(store.state.configs, name));
      if (kind === "settings") setScreen("settings");
      if (kind === "newch") Editors.addChannel();
      if (kind === "newq") Editors.addQuery(byName(store.state.channels, name));
    }
    // The page lays out once at the configured window size, before resize_panel fits the window to the
    // panel: measure-dependent passes run again whenever the viewport changes.
    window.addEventListener("resize", () => { snapText(); truncateMiddle(); pushOut(); });
    syncMenuBar();
    setInterval(tickTimes, 15000);
    window.PatrolPanel = { store, renderAll, applyLayout, derivedPanelWidth };
    document.documentElement.dataset.ready = "1";
    const report = window.__TAURI__?.core?.invoke;
    if (report) {
      const gutters = [...document.querySelectorAll(".scroll, .sb-scroll")]
        .map((el) => `${el.id || el.className}=${el.offsetWidth - el.clientWidth}`).join(" ");
      report("ui_log", { msg: `scrollbar gutters: ${gutters}` });
    }
  }
  boot();
})();
