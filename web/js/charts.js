export function formatSpeed(cpm, unit) {
  const factor = unit === "cpm" ? 1 : unit === "wps" ? 1 / 300 : unit === "cps" ? 1 / 60 : 0.2;
  return (cpm * factor).toFixed(1);
}

export function unitLabel(unit) {
  return (unit || "wpm").toLowerCase();
}

export function formatDurationMs(ms) {
  const totalSec = Math.floor((ms || 0) / 1000);
  const h = Math.floor(totalSec / 3600);
  const m = Math.floor((totalSec % 3600) / 60);
  const s = totalSec % 60;
  if (h > 0) return `${h}h ${m}m`;
  if (m > 0) return `${m}m ${s}s`;
  return `${s}s`;
}

export function escHtml(str) {
  return String(str)
    .replace(/&/g, "&amp;")
    .replace(/</g, "&lt;")
    .replace(/>/g, "&gt;")
    .replace(/"/g, "&quot;");
}

export function renderCharsHtml(chars, whitespaceStyle = "bullet") {
  let html = "";
  let wordBuf = "";

  const flushWord = () => {
    if (wordBuf) {
      html += `<span class="word-unit">${wordBuf}</span>`;
      wordBuf = "";
    }
  };

  for (const c of chars) {
    if (c.code_point === 32) {
      flushWord();
      const display = whitespaceStyle === "bullet" ? "·" : " ";
      const cls = ["ch", `ch-${c.attr}`, "ch-space"].join(" ");
      html += `<span class="${cls}">${display}</span><wbr>`;
    } else {
      const cls = ["ch", `ch-${c.attr}`].join(" ");
      wordBuf += `<span class="${cls}">${escHtml(c.ch)}</span>`;
    }
  }
  flushWord();
  return html;
}

export function renderKeyboardSvg(keys, { nextCombo, shiftNeeded, pressedKeyIds, showColors, showPointers, heatmap }) {
  const margin = 15;
  const keySize = 40;
  const keyGap = 2;
  const width = margin * 2 + 15 * keySize - keyGap; // 628
  const height = margin * 2 + 5 * keySize - keyGap; // 228
  let pointerCircle = "";

  const rows = keys
    .map((k) => {
      const isTarget = showPointers && nextCombo && nextCombo.key_id === k.id;
      const isShiftTarget =
        showPointers && shiftNeeded && (k.id === "ShiftLeft" || k.id === "ShiftRight");
      const isPressed = pressedKeyIds && pressedKeyIds.has(k.id);

      let heatFill = "";
      if (heatmap && k.primary != null) {
        const ratio = heatmap.get(k.primary);
        if (ratio != null) {
          const clamped = Math.max(0, Math.min(1, ratio));
          const hue = Math.round(clamped * 135);
          heatFill = ` style="fill: hsla(${hue}, 65%, 45%, 0.45); stroke: hsla(${hue}, 70%, 45%, 0.75);"`;
        }
      }

      const cls = [
        "kb-key",
        showColors ? `zone-${k.finger}` : "no-zones",
        isPressed ? "pressed" : "",
      ]
        .filter(Boolean)
        .join(" ");

      const x = margin + k.x * keySize;
      const y = margin + k.y * keySize;
      const w = k.w * keySize - keyGap;
      const h = k.h * keySize - keyGap;

      if (isTarget || isShiftTarget) {
        const cx = x + w / 2;
        const cy = y + h / 2;
        const r = Math.min(w, h) * 0.56;
        pointerCircle += `<circle class="kb-pointer-ring" cx="${cx}" cy="${cy}" r="${r}" />`;
      }

      let labelMarkup = "";
      if (k.label) {
        labelMarkup = `<text class="kb-label-small" x="${x + w / 2}" y="${y + h / 2}">${escHtml(k.label)}</text>`;
      } else if (k.primary != null) {
        const mainCh = String.fromCodePoint(k.primary).toUpperCase();
        const shiftCh = k.shifted != null ? String.fromCodePoint(k.shifted) : "";
        const showShift = shiftCh && shiftCh.toLowerCase() !== mainCh.toLowerCase();
        if (showShift) {
          labelMarkup = `
            <text class="kb-sub" x="${x + w * 0.28}" y="${y + h * 0.34}">${escHtml(shiftCh)}</text>
            <text x="${x + w * 0.28}" y="${y + h * 0.7}">${escHtml(mainCh)}</text>
          `;
        } else {
          labelMarkup = `<text x="${x + w * 0.32}" y="${y + h * 0.42}">${escHtml(mainCh)}</text>`;
        }
      }

      const homingBar = k.homing
        ? `<circle cx="${x + w * 0.5}" cy="${y + h * 0.8}" r="2.6" fill="var(--ink)"/>`
        : "";

      return `<g class="${cls}" data-key-id="${k.id}">
        <rect x="${x}" y="${y}" width="${w}" height="${h}" rx="3.5" ry="3.5"${heatFill} />
        ${labelMarkup}
        ${homingBar}
      </g>`;
    })
    .join("");

  return `<svg class="keyboard-svg" viewBox="0 0 ${width} ${height}" role="img" aria-label="Virtual keyboard">${rows}${pointerCircle}</svg>`;
}

export function renderLineChartSvg(points, { yLabel, targetY, color = "#3d78d8", secondaryPoints = null, secondaryColor = "#2ca35a" }) {
  const W = 760;
  const H = 220;
  const pad = { top: 18, right: 20, bottom: 28, left: 48 };
  const plotW = W - pad.left - pad.right;
  const plotH = H - pad.top - pad.bottom;

  if (!points || points.length === 0) {
    return `<svg class="chart-svg" viewBox="0 0 ${W} ${H}"><text x="${W / 2}" y="${H / 2}" text-anchor="middle" fill="var(--ink-dim)" font-size="13">Complete at least one lesson to see chart data</text></svg>`;
  }

  const allY = points.map((p) => p.y).concat(targetY != null ? [targetY] : []);
  const minY = Math.max(0, Math.floor(Math.min(...allY) * 0.85));
  const maxY = Math.max(minY + 10, Math.ceil(Math.max(...allY) * 1.1));
  const minX = points[0].x;
  const maxX = Math.max(minX + 1, points[points.length - 1].x);

  const sx = (x) => pad.left + ((x - minX) / (maxX - minX)) * plotW;
  const sy = (y) => pad.top + plotH - ((y - minY) / (maxY - minY)) * plotH;

  const gridLines = [0, 0.25, 0.5, 0.75, 1]
    .map((t) => {
      const val = minY + (maxY - minY) * t;
      const py = sy(val);
      return `
        <line x1="${pad.left}" y1="${py}" x2="${W - pad.right}" y2="${py}" stroke="var(--chart-grid)" stroke-width="1"/>
        <text x="${pad.left - 8}" y="${py + 4}" text-anchor="end" fill="var(--ink-muted)" font-size="11">${val.toFixed(0)}</text>
      `;
    })
    .join("");

  const pathD = points
    .map((p, i) => `${i === 0 ? "M" : "L"}${sx(p.x).toFixed(1)},${sy(p.y).toFixed(1)}`)
    .join(" ");

  const targetLine =
    targetY != null
      ? `<line x1="${pad.left}" y1="${sy(targetY)}" x2="${W - pad.right}" y2="${sy(targetY)}" stroke="var(--purple)" stroke-width="1.5" stroke-dasharray="5,4"/>
         <text x="${W - pad.right - 4}" y="${sy(targetY) - 5}" text-anchor="end" fill="var(--purple)" font-size="11">Target ${targetY.toFixed(0)} ${yLabel}</text>`
      : "";

  let secMarkup = "";
  if (secondaryPoints && secondaryPoints.length > 0) {
    const sySec = (y) => pad.top + plotH - (Math.max(0, Math.min(100, y)) / 100) * plotH;
    const secD = secondaryPoints
      .map((p, i) => `${i === 0 ? "M" : "L"}${sx(p.x).toFixed(1)},${sySec(p.y).toFixed(1)}`)
      .join(" ");
    secMarkup = `<path d="${secD}" fill="none" stroke="${secondaryColor}" stroke-width="1.6" opacity="0.7"/>`;
  }

  return `<svg class="chart-svg" viewBox="0 0 ${W} ${H}">
    ${gridLines}
    ${targetLine}
    ${secMarkup}
    <path d="${pathD}" fill="none" stroke="${color}" stroke-width="2.2" stroke-linejoin="round" stroke-linecap="round"/>
    <text x="${pad.left}" y="${H - 6}" fill="var(--ink-muted)" font-size="11">#${minX}</text>
    <text x="${W - pad.right}" y="${H - 6}" text-anchor="end" fill="var(--ink-muted)" font-size="11">#${maxX}</text>
  </svg>`;
}

export function renderBarChartSvg(bars, { targetY, unit }) {
  const W = 760;
  const H = 220;
  const pad = { top: 18, right: 20, bottom: 28, left: 42 };
  const plotW = W - pad.left - pad.right;
  const plotH = H - pad.top - pad.bottom;

  if (!bars || bars.length === 0) {
    return `<svg class="chart-svg" viewBox="0 0 ${W} ${H}"></svg>`;
  }

  const maxY = Math.max(targetY ? targetY * 1.2 : 50, ...bars.map((b) => b.value), 10);
  const sy = (v) => pad.top + plotH - (Math.min(maxY, Math.max(0, v)) / maxY) * plotH;
  const bw = plotW / bars.length;

  const rects = bars
    .map((b, i) => {
      const bx = pad.left + i * bw + bw * 0.16;
      const w = Math.max(4, bw * 0.68);
      const y = sy(b.value);
      const h = Math.max(2, pad.top + plotH - y);
      const fill = b.value === 0 ? "var(--surface-2)" : b.color || "var(--accent)";
      return `
        <g>
          <title>${escHtml(b.label)}: ${b.value.toFixed(1)} ${unit}</title>
          <rect x="${bx.toFixed(1)}" y="${y.toFixed(1)}" width="${w.toFixed(1)}" height="${h.toFixed(1)}" rx="3" fill="${fill}"/>
          <text x="${(bx + w / 2).toFixed(1)}" y="${H - 9}" text-anchor="middle" fill="var(--ink-muted)" font-size="11">${escHtml(b.label)}</text>
        </g>
      `;
    })
    .join("");

  const targetLine = targetY
    ? `<line x1="${pad.left}" y1="${sy(targetY)}" x2="${W - pad.right}" y2="${sy(targetY)}" stroke="var(--purple)" stroke-width="1.5" stroke-dasharray="5,4"/>`
    : "";

  return `<svg class="chart-svg" viewBox="0 0 ${W} ${H}">
    <line x1="${pad.left}" y1="${pad.top + plotH}" x2="${W - pad.right}" y2="${pad.top + plotH}" stroke="var(--border)"/>
    ${rects}
    ${targetLine}
  </svg>`;
}

export function renderCalendarSvg(daily) {
  const W = 760;
  const H = 128;
  const byDay = new Map(daily.map((d) => [d.date_key, d]));
  const today = new Date();
  const cols = 26;
  const cell = 13;
  const gap = 3;
  const startX = 12;
  const startY = 14;

  const end = new Date(Date.UTC(today.getUTCFullYear(), today.getUTCMonth(), today.getUTCDate()));
  const totalDays = cols * 7;
  const cells = [];

  for (let i = 0; i < totalDays; i++) {
    const d = new Date(end.getTime() - (totalDays - 1 - i) * 86_400_000);
    const key = d.toISOString().slice(0, 10);
    const entry = byDay.get(key);
    const col = Math.floor(i / 7);
    const row = i % 7;
    const x = startX + col * (cell + gap);
    const y = startY + row * (cell + gap);
    let fill = "var(--surface-2)";
    if (entry) {
      if (entry.count >= 20) fill = "#2ca35a";
      else if (entry.count >= 10) fill = "#4bc077";
      else if (entry.count >= 4) fill = "#7ad69c";
      else fill = "#aae7c0";
    }
    const tip = entry ? `${key}: ${entry.count} lessons (${formatDurationMs(entry.time_ms)})` : `${key}: 0 lessons`;
    cells.push(`<rect x="${x}" y="${y}" width="${cell}" height="${cell}" rx="2.5" fill="${fill}"><title>${tip}</title></rect>`);
  }

  return `<svg class="chart-svg" viewBox="0 0 ${W} ${H}">${cells.join("")}</svg>`;
}
