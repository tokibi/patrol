// Patrol's menu bar label (App/MenuBarLabel.swift), rendered to a 2x PNG for the tray's template icon:
//   HStack(spacing: 6) { [exclamationmark.triangle.fill] + per menu bar channel HStack(spacing: 2) { symbol, count } }
//   .font(.system(size: 13, weight: .medium)).fixedSize().frame(height: 18)
// Only the alpha matters (template image), so everything is drawn black.
(() => {
  const SCALE = 2;
  const HEIGHT = 18;
  const PART_SPACING = 6;
  const ICON_TEXT_SPACING = 2;
  const FONT = `500 ${13 * SCALE}px -apple-system, system-ui, "Helvetica Neue", sans-serif`;

  // render-symbols.swift writes each symbol at 13pt medium; the @2x PNG is SwiftUI's box at 2x.
  function loadSymbol(name) {
    const img = new Image();
    img.src = `symbols/${name.replaceAll(".", "-")}_13_medium@2x.png`;
    return img.decode().then(() => img, () => null);
  }

  async function renderMenuBarLabel(store) {
    const parts = [];
    if (store.hasCIFailure()) parts.push({ symbol: "exclamationmark.triangle.fill", text: null, channelID: null });
    for (const seg of store.badgeSegments()) {
      parts.push({ symbol: seg.symbolName || "questionmark.circle.dashed", text: String(seg.count), channelID: seg.channelID });
    }
    // With no menu bar channel the label would be empty; Patrol shows the "tray" symbol instead.
    if (!parts.length) parts.push({ symbol: "tray", text: null, channelID: null });

    const canvas = document.createElement("canvas");
    const ctx = canvas.getContext("2d");
    ctx.font = FONT;
    const metrics = ctx.measureText("0");
    const ascent = metrics.fontBoundingBoxAscent / SCALE;
    const descent = metrics.fontBoundingBoxDescent / SCALE;

    for (const part of parts) {
      part.img = await loadSymbol(part.symbol);
      part.iconW = part.img ? part.img.naturalWidth / SCALE : 0;
      part.iconH = part.img ? part.img.naturalHeight / SCALE : 0;
      // SwiftUI rounds a Text's width up to the render scale's pixel grid (ImageRenderer.scale = 2).
      part.textW = part.text ? Math.ceil(ctx.measureText(part.text).width) / SCALE : 0;
      part.width = part.iconW + (part.text ? ICON_TEXT_SPACING + part.textW : 0);
    }
    const width = parts.reduce((sum, p) => sum + p.width, 0) + PART_SPACING * (parts.length - 1);

    canvas.width = Math.ceil(width * SCALE);
    canvas.height = HEIGHT * SCALE;
    ctx.font = FONT;
    ctx.fillStyle = "#000";
    ctx.textBaseline = "alphabetic";

    const hits = [];
    let x = 0;
    for (const part of parts) {
      if (part.img) ctx.drawImage(part.img, x * SCALE, ((HEIGHT - part.iconH) / 2) * SCALE);
      if (part.text) {
        const top = (HEIGHT - (ascent + descent)) / 2;
        ctx.fillText(part.text, (x + part.iconW + ICON_TEXT_SPACING) * SCALE, (top + ascent) * SCALE);
      }
      if (part.channelID) hits.push({ channelId: part.channelID, start: x, end: x + part.width });
      x += part.width + PART_SPACING;
    }

    const blob = await new Promise((resolve) => canvas.toBlob(resolve, "image/png"));
    const png = Array.from(new Uint8Array(await blob.arrayBuffer()));
    return { png, widthPt: width, hits, font: `${ctx.font} → "10" ${(ctx.measureText("10").width / SCALE).toFixed(2)}pt` };
  }

  window.renderMenuBarLabel = renderMenuBarLabel;
})();
