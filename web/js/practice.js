import { WasmPracticeEngine } from "/pkg/keybr_wasm.js";
import { playFeedbackSound } from "./audio.js";
import {
  escHtml,
  formatDurationMs,
  formatSpeed,
  renderCharsHtml,
  renderKeyboardSvg,
  unitLabel,
} from "./charts.js";

const VIEW_MODES = ["normal", "compact"];

export function mountPractice(container, ctx) {
  let engine = new WasmPracticeEngine(
    JSON.stringify(ctx.getSettings()),
    JSON.stringify(ctx.getResults()),
    Math.floor(Math.random() * 0xffffffff),
    Date.now()
  );

  let snap = engine.snapshot();
  let isFocused = false;
  let lastKeyTs = 0;
  let lastActiveBox = "text"; // tracks which free box is in front ("text" | "kb")
  const pressedKeys = new Set();

  container.innerHTML = `
    <div class="practice-root">
      <div id="practice-top-row" class="practice-top-row">
        <!-- Section 1: Fixed Minimal Metrics & Keys -->
        <section id="practice-indicators" class="section-1-fixed"></section>

        <!-- Minimal Icon Toolbar (Help, Reset, Skip, Mode, Reset Layout, Settings) -->
        <div class="practice-icon-bar">
          <button id="btn-help-open" class="mini-icon-btn" type="button" title="How it works &amp; shortcuts">
            <svg width="17" height="17" viewBox="0 0 24 24" fill="currentColor"><path d="M12 2C6.48 2 2 6.48 2 12s4.48 10 10 10 10-4.48 10-10S17.52 2 12 2zm1 17h-2v-2h2v2zm2.07-7.75-.9.92C13.45 12.9 13 13.5 13 15h-2v-.5c0-1.1.45-2.1 1.17-2.83l1.24-1.26c.37-.36.59-.86.59-1.41 0-1.1-.9-2-2-2s-2 .9-2 2H8c0-2.21 1.79-4 4-4s4 1.79 4 4c0 .88-.36 1.68-.93 2.25z"/></svg>
          </button>
          <button id="btn-reset-lesson" class="mini-icon-btn" type="button" title="Reset lesson (Esc or Ctrl+R)">
            <svg width="17" height="17" viewBox="0 0 24 24" fill="currentColor"><path d="M12 5V1L7 6l5 5V7c3.31 0 6 2.69 6 6s-2.69 6-6 6-6-2.69-6-6H4c0 4.42 3.58 8 8 8s8-3.58 8-8-3.58-8-8-8z"/></svg>
          </button>
          <button id="btn-skip-lesson" class="mini-icon-btn" type="button" title="Skip lesson (Ctrl+Enter)">
            <svg width="17" height="17" viewBox="0 0 24 24" fill="currentColor"><path d="M6 18l8.5-6L6 6v12zM16 6v12h2V6h-2z"/></svg>
          </button>
          <button id="btn-view-mode" class="mini-icon-btn" type="button" title="Switch layout mode (Full / Compact)">
            <svg width="17" height="17" viewBox="0 0 24 24" fill="currentColor"><path d="M19 3H5c-1.1 0-2 .9-2 2v14c0 1.1.9 2 2 2h14c1.1 0 2-.9 2-2V5c0-1.1-.9-2-2-2zm0 16H5V5h14v14zM7 7h5v5H7z"/></svg>
          </button>
          <button id="btn-reset-layout" class="mini-icon-btn" type="button" title="Reset section positions &amp; zoom">
            <svg width="17" height="17" viewBox="0 0 24 24" fill="currentColor"><path d="M3 3h8v2H5v6H3V3zm18 0h-8v2h6v6h2V3zM3 21h8v-2H5v-6H3v8zm18 0h-8v-2h6v-6h2v8z"/></svg>
          </button>
          <button id="btn-inline-settings" class="mini-icon-btn" type="button" title="Settings">
            <svg width="17" height="17" viewBox="0 0 24 24" fill="currentColor"><path d="M19.14 12.94c.04-.3.06-.61.06-.94 0-.32-.02-.64-.07-.94l2.03-1.58a.49.49 0 0 0 .12-.61l-1.92-3.32a.49.49 0 0 0-.59-.22l-2.39.96c-.5-.38-1.03-.7-1.62-.94l-.36-2.54a.484.484 0 0 0-.48-.41h-3.84c-.24 0-.43.17-.47.41l-.36 2.54c-.59.24-1.13.57-1.62.94l-2.39-.96a.49.49 0 0 0-.59.22L2.74 8.87c-.12.21-.08.47.12.61l2.03 1.58c-.05.3-.09.63-.09.94s.02.64.07.94l-2.03 1.58a.49.49 0 0 0-.12.61l1.92 3.32c.12.22.37.29.59.22l2.39-.96c.5.38 1.03.7 1.62.94l.36 2.54c.05.24.24.41.48.41h3.84c.24 0 .44-.17.47-.41l.36-2.54c.59-.24 1.13-.56 1.62-.94l2.39.96c.22.08.47 0 .59-.22l1.92-3.32c.12-.22.07-.47-.12-.61l-2.01-1.58zM12 15.6c-1.98 0-3.6-1.62-3.6-3.6s1.62-3.6 3.6-3.6 3.6 1.62 3.6 3.6-1.62 3.6-3.6 3.6z"/></svg>
          </button>
        </div>
      </div>

      <!-- Free Workspace Stage: Section 2 (Text) & Section 3 (Keyboard) -->
      <div id="practice-stage" class="workspace-stage">
        <!-- Section 2: Typing Sentences -->
        <section id="practice-typing-card" class="free-section free-section-text" tabindex="0">
          <div id="practice-text-flow" class="text-flow"></div>
          <div id="practice-focus-overlay" class="activate-pill">Click or press Enter to activate…</div>
          <div id="prac-text-resizer" class="resize-corner" title="Drag corner to resize text (or hold + scroll / Ctrl + scroll)">
            <svg width="12" height="12" viewBox="0 0 12 12"><path d="M11 3L3 11M11 7L7 11" stroke="currentColor" stroke-width="1.6" stroke-linecap="round"/></svg>
          </div>
        </section>

        <!-- Section 3: Virtual Keyboard with Finger Placement Hands -->
        <section id="practice-keyboard-card" class="free-section free-section-kb">
          <div class="kb-relative">
            <div id="practice-kb-svg-host"></div>
            <div id="practice-hands-overlay" class="hands-overlay">
              <img src="/assets/hands-placement.svg" alt="Touch typing finger placement guide" draggable="false" />
            </div>
          </div>
          <div id="prac-kb-resizer" class="resize-corner" title="Drag corner to resize keyboard (or hold + scroll / Ctrl + scroll)">
            <svg width="12" height="12" viewBox="0 0 12 12"><path d="M11 3L3 11M11 7L7 11" stroke="currentColor" stroke-width="1.6" stroke-linecap="round"/></svg>
          </div>
        </section>
      </div>
    </div>
  `;

  const topRowEl = container.querySelector("#practice-top-row");
  const indicatorsEl = container.querySelector("#practice-indicators");
  const stageEl = container.querySelector("#practice-stage");
  const cardEl = container.querySelector("#practice-typing-card");
  const flowEl = container.querySelector("#practice-text-flow");
  const overlayEl = container.querySelector("#practice-focus-overlay");
  const kbEl = container.querySelector("#practice-keyboard-card");
  const kbHostEl = container.querySelector("#practice-kb-svg-host");
  const handsEl = container.querySelector("#practice-hands-overlay");
  const btnMode = container.querySelector("#btn-view-mode");

  let viewMode = localStorage.getItem("keybr.rs.viewMode") || "normal";
  if (!VIEW_MODES.includes(viewMode)) viewMode = "normal";

  function deltaBadge(val, isPercent = false, isScore = false) {
    if (!Number.isFinite(val) || Math.abs(val) < 0.05) return "";
    const sign = val > 0 ? "↑+" : "↓";
    const cls = val > 0 ? "pos" : "neg";
    const formatted = isScore
      ? Math.round(val)
      : isPercent
        ? `${val.toFixed(1)}%`
        : val.toFixed(1);
    return `<span class="metric-delta ${cls}">(${sign}${formatted})</span>`;
  }

  function rectsOverlap(a, b) {
    return !(a.right <= b.left || a.left >= b.right || a.bottom <= b.top || a.top >= b.bottom);
  }

  function updateOverlapBlur() {
    indicatorsEl.classList.remove("blurred-back");
    cardEl.classList.remove("blurred-back");
    kbEl.classList.remove("blurred-back");

    const r1 = indicatorsEl.getBoundingClientRect();
    const r2 = cardEl.getBoundingClientRect();
    const r3 = viewMode === "normal" ? kbEl.getBoundingClientRect() : null;

    if (rectsOverlap(r1, r2)) {
      indicatorsEl.classList.add("blurred-back");
    }
    if (r3 && rectsOverlap(r1, r3)) {
      indicatorsEl.classList.add("blurred-back");
    }
    if (r3 && rectsOverlap(r2, r3)) {
      if (lastActiveBox === "kb") {
        cardEl.classList.add("blurred-back");
        cardEl.style.zIndex = "3";
        kbEl.style.zIndex = "6";
      } else {
        kbEl.classList.add("blurred-back");
        kbEl.style.zIndex = "3";
        cardEl.style.zIndex = "6";
      }
    } else {
      cardEl.style.zIndex = "4";
      kbEl.style.zIndex = "3";
    }
  }

  function applyModesAndPositions() {
    const s = ctx.getSettings();
    const showKeyboard = viewMode === "normal";

    indicatorsEl.style.display = "grid";
    kbEl.style.display = showKeyboard ? "block" : "none";
    topRowEl.classList.remove("bare-only");
    stageEl.classList.remove("bare-stage");

    btnMode.title =
      viewMode === "normal"
        ? "Mode 1: All sections (click for Compact mode)"
        : "Mode 2: Metrics + Text (click for Full mode)";

    cardEl.style.transform = `translate(${s.text_x || 0}px, ${s.text_y || 0}px)`;
    kbEl.style.transform = `translate(${s.kb_x || 0}px, ${s.kb_y || 0}px)`;

    const blurred = !isFocused;
    cardEl.classList.toggle("unfocused-blur", blurred);
    overlayEl.style.display = blurred ? "block" : "none";
    handsEl.style.opacity = blurred ? "0.95" : "0";

    requestAnimationFrame(updateOverlapBlur);
  }

  function renderAll() {
    const s = ctx.getSettings();
    const u = unitLabel(s.speed_unit);
    const factor = s.speed_unit === "cpm" ? 1 : s.speed_unit === "wps" ? 1 / 300 : s.speed_unit === "cps" ? 1 / 60 : 0.2;
    const { summary, today_time_ms, lesson_keys, learning_rate } = snap;
    const focusedKey = lesson_keys.find((k) => k.is_focused);

    cardEl.className = `free-section free-section-text caret-${s.caret_style || "underline"}${isFocused ? " focused" : ""}`;

    const pillsHtml = lesson_keys
      .map((k) => {
        const conf = k.confidence ?? 0;
        let cls = "key-tile";
        if (k.is_included) cls += " included";
        if (k.confidence != null) {
          if (conf >= 1.0) cls += " conf-high";
          else if (conf >= 0.72) cls += " conf-mid";
          else cls += " conf-low";
        }
        if (k.is_focused) cls += " focused";

        const speedTxt =
          k.time_to_type != null ? `${formatSpeed(60000 / k.time_to_type, s.speed_unit)}${u}` : "no data";
        const bestTxt =
          k.best_time_to_type != null
            ? `${formatSpeed(60000 / k.best_time_to_type, s.speed_unit)}${u}`
            : "—";

        return `<span class="${cls}">${escHtml(k.letter.label.toUpperCase())}
          <span class="key-tile-tooltip">
            <strong>${escHtml(k.letter.label.toUpperCase())}</strong> · Current: ${speedTxt}<br/>
            Best: ${bestTxt}
          </span>
        </span>`;
      })
      .join("");

    const goalMs = (s.daily_goal_min || 0) * 60_000;
    const goalPct = goalMs > 0 ? Math.min(100, Math.round((today_time_ms / goalMs) * 100)) : 0;

    const currentBestTxt =
      focusedKey && focusedKey.best_time_to_type != null
        ? `${formatSpeed(60000 / focusedKey.best_time_to_type, s.speed_unit)}${u}`
        : "—";
    const lrTxt =
      learning_rate && learning_rate.remaining_lessons != null
        ? `Est. remaining: <strong>${learning_rate.remaining_lessons}</strong> lessons`
        : "";

    const displayTarget =
      s.speed_unit === "cpm" ? Math.round(s.target_speed_cpm) : Math.round(s.target_speed_cpm / 5);

    indicatorsEl.innerHTML = `
      <div class="ind-label">Metrics:</div>
      <div class="metrics-fixed">
        <span class="metric-pair">
          <span class="metric-k">Speed:</span>
          <span class="metric-v">${summary.count ? formatSpeed(summary.speed.last, s.speed_unit) : "0.0"}${u}</span>
          ${summary.count > 1 ? deltaBadge(summary.speed.delta * factor) : ""}
        </span>
        <span class="metric-pair">
          <span class="metric-k">Accuracy:</span>
          <span class="metric-v">${summary.count ? (summary.accuracy.last * 100).toFixed(1) : "0.0"}%</span>
          ${summary.count > 1 ? deltaBadge(summary.accuracy.delta * 100, true) : ""}
        </span>
        <span class="metric-pair">
          <span class="metric-k">Score:</span>
          <span class="metric-v">${summary.count ? Math.round(summary.score.last) : 0}</span>
          ${summary.count > 1 ? deltaBadge(summary.score.delta, false, true) : ""}
        </span>
      </div>

      <div class="ind-label">All keys:</div>
      <div class="keyset-row">${pillsHtml}</div>

      <div class="ind-label">Current key:</div>
      <div class="current-key-line">
        <div class="current-key-main">
          ${
            focusedKey
              ? `<span class="key-tile included focused">${escHtml(focusedKey.letter.label.toUpperCase())}</span>
                 <span>Best typing speed: <strong>${currentBestTxt}</strong></span>
                 <span>${lrTxt}</span>`
              : `<span>All keys reached target speed (<strong>${displayTarget}${u}</strong>)!</span>`
          }
        </div>
        <label class="target-inline" title="Target speed to unlock next letter">
          <span>Target:</span>
          <input id="prac-target-input" type="number" min="${s.speed_unit === "cpm" ? 75 : 15}" max="${s.speed_unit === "cpm" ? 750 : 150}" step="${s.speed_unit === "cpm" ? 5 : 1}" value="${displayTarget}" />
          <span>${u}</span>
        </label>
      </div>

      ${
        goalMs > 0
          ? `<div class="ind-label">Daily goal:</div>
             <div class="daily-goal-line">
               <span><strong>${goalPct}%</strong>/${s.daily_goal_min} minutes</span>
               <div class="goal-track"><div class="goal-fill" style="width:${goalPct}%"></div></div>
             </div>`
          : ""
      }
    `;

    const targetInput = indicatorsEl.querySelector("#prac-target-input");
    if (targetInput) {
      targetInput.addEventListener("change", () => {
        const raw = Number(targetInput.value) || displayTarget;
        const cpm = s.speed_unit === "cpm" ? raw : raw * 5;
        const clamped = Math.max(75, Math.min(750, cpm));
        ctx.updateSettings({ target_speed_cpm: clamped });
        cardEl.focus();
      });
      targetInput.addEventListener("keydown", (e) => e.stopPropagation());
    }

    flowEl.innerHTML = renderCharsHtml(snap.chars, s.whitespace_style || "bullet");
    renderKeyboard();
    applyModesAndPositions();
  }

  function renderKeyboard() {
    const s = ctx.getSettings();
    kbHostEl.innerHTML = renderKeyboardSvg(snap.keyboard_keys, {
      nextCombo: snap.next_combo,
      shiftNeeded: snap.shift_combo_needed,
      pressedKeyIds: pressedKeys,
      showColors: s.show_key_colors,
      showPointers: s.show_pointers && isFocused,
    });
  }

  function setupFreeBox({ el, resizerEl, boxId, scaleKey, minScale, maxScale, xKey, yKey, focusOnClick }) {
    let pressing = false;
    let moved = false;
    let startClientX = 0;
    let startClientY = 0;
    let startX = 0;
    let startY = 0;
    let curX = 0;
    let curY = 0;

    // Corner drag-to-resize (works on mouse and trackpad, stops immediately on release)
    let resizing = false;
    let resizeStartX = 0;
    let resizeStartY = 0;
    let resizeBaseScale = 1;
    let curScale = 1;

    resizerEl.addEventListener("pointerdown", (e) => {
      if (e.button !== 0) return;
      e.stopPropagation();
      e.preventDefault();
      resizing = true;
      lastActiveBox = boxId;
      el.classList.add("is-resizing");
      resizeStartX = e.clientX;
      resizeStartY = e.clientY;
      resizeBaseScale = ctx.getSettings()[scaleKey] || 1;
      curScale = resizeBaseScale;
      resizerEl.setPointerCapture(e.pointerId);
    });

    resizerEl.addEventListener("pointermove", (e) => {
      if (!resizing) return;
      const delta = (e.clientX - resizeStartX + (e.clientY - resizeStartY)) / 320;
      curScale = Math.max(minScale, Math.min(maxScale, Number((resizeBaseScale + delta).toFixed(2))));
      const cssVar = scaleKey === "text_scale" ? "--text-scale" : "--kb-scale";
      document.documentElement.style.setProperty(cssVar, String(curScale));
      updateOverlapBlur();
    });

    const endResize = (e) => {
      if (!resizing) return;
      resizing = false;
      el.classList.remove("is-resizing");
      try {
        resizerEl.releasePointerCapture(e.pointerId);
      } catch {}
      if (curScale !== resizeBaseScale) {
        ctx.updateSettings({ [scaleKey]: curScale });
      }
    };
    resizerEl.addEventListener("pointerup", endResize);
    resizerEl.addEventListener("pointercancel", endResize);

    el.addEventListener("pointerdown", (e) => {
      if (e.button !== 0 || resizing) return;
      pressing = true;
      moved = false;
      lastActiveBox = boxId;

      const s = ctx.getSettings();
      startClientX = e.clientX;
      startClientY = e.clientY;
      startX = s[xKey] || 0;
      startY = s[yKey] || 0;
      curX = startX;
      curY = startY;
      el.setPointerCapture(e.pointerId);
    });

    el.addEventListener("pointermove", (e) => {
      if (!pressing) return;
      const dx = e.clientX - startClientX;
      const dy = e.clientY - startClientY;
      if (!moved && (Math.abs(dx) > 4 || Math.abs(dy) > 4)) {
        moved = true;
        el.classList.add("is-dragging");
      }
      if (moved) {
        curX = Math.round(startX + dx);
        curY = Math.round(startY + dy);
        el.style.transform = `translate(${curX}px, ${curY}px)`;
        updateOverlapBlur();
      }
    });

    const endPress = (e) => {
      if (!pressing) return;
      el.classList.remove("is-dragging");
      try {
        el.releasePointerCapture(e.pointerId);
      } catch {}

      if (moved) {
        ctx.updateSettings({
          [xKey]: curX,
          [yKey]: curY,
        });
      } else if (focusOnClick) {
        cardEl.focus();
      }
      pressing = false;
      moved = false;
    };

    el.addEventListener("pointerup", endPress);
    el.addEventListener("pointercancel", endPress);

    el.addEventListener(
      "wheel",
      (e) => {
        if (!pressing && !e.ctrlKey && !e.altKey) return;
        e.preventDefault();
        lastActiveBox = boxId;
        const cur = ctx.getSettings()[scaleKey] || 1;
        const step = e.deltaY < 0 ? 0.06 : -0.06;
        const next = Math.max(minScale, Math.min(maxScale, Number((cur + step).toFixed(2))));
        if (next !== cur) {
          ctx.updateSettings({ [scaleKey]: next });
        }
      },
      { passive: false }
    );
  }

  setupFreeBox({
    el: cardEl,
    resizerEl: container.querySelector("#prac-text-resizer"),
    boxId: "text",
    scaleKey: "text_scale",
    minScale: 0.65,
    maxScale: 2.0,
    xKey: "text_x",
    yKey: "text_y",
    focusOnClick: true,
  });

  setupFreeBox({
    el: kbEl,
    resizerEl: container.querySelector("#prac-kb-resizer"),
    boxId: "kb",
    scaleKey: "keyboard_scale",
    minScale: 0.55,
    maxScale: 1.5,
    xKey: "kb_x",
    yKey: "kb_y",
    focusOnClick: false,
  });

  btnMode.addEventListener("click", () => {
    const idx = VIEW_MODES.indexOf(viewMode);
    viewMode = VIEW_MODES[(idx + 1) % VIEW_MODES.length];
    localStorage.setItem("keybr.rs.viewMode", viewMode);
    applyModesAndPositions();
    cardEl.focus();
  });

  container.querySelector("#btn-reset-layout").addEventListener("click", () => {
    ctx.updateSettings({
      text_scale: 1.0,
      keyboard_scale: 1.0,
      text_x: 0,
      text_y: 0,
      kb_x: 0,
      kb_y: 0,
      layout_swapped: false,
    });
    ctx.toast("Layout reset to default");
  });

  container.querySelector("#btn-help-open").addEventListener("click", () => {
    document.getElementById("help-backdrop")?.classList.remove("hidden");
  });

  container.querySelector("#btn-inline-settings").addEventListener("click", () => {
    document.getElementById("btn-open-settings")?.click();
  });

  cardEl.addEventListener("focus", () => {
    isFocused = true;
    applyModesAndPositions();
    renderKeyboard();
  });
  cardEl.addEventListener("blur", () => {
    isFocused = false;
    pressedKeys.clear();
    applyModesAndPositions();
    renderKeyboard();
  });

  function onWindowKeyDown(e) {
    if (e.key === "Enter" && !isFocused) {
      const modalHidden = document.getElementById("settings-backdrop")?.classList.contains("hidden");
      const helpHidden = document.getElementById("help-backdrop")?.classList.contains("hidden");
      if (modalHidden && helpHidden && document.activeElement?.tagName !== "INPUT") {
        e.preventDefault();
        cardEl.focus();
      }
    }
  }
  window.addEventListener("keydown", onWindowKeyDown);

  container.querySelector("#btn-reset-lesson").addEventListener("click", () => {
    lastKeyTs = 0;
    snap = engine.reset_lesson();
    renderAll();
    cardEl.focus();
  });

  container.querySelector("#btn-skip-lesson").addEventListener("click", () => {
    lastKeyTs = 0;
    snap = engine.skip_lesson();
    renderAll();
    cardEl.focus();
  });

  function onKeyDown(e) {
    if (!isFocused) return;
    if (e.metaKey || e.altKey) return;

    if (e.key === "Escape" || (e.ctrlKey && (e.key === "r" || e.key === "R"))) {
      e.preventDefault();
      lastKeyTs = 0;
      snap = engine.reset_lesson();
      renderAll();
      return;
    }
    if (e.ctrlKey && e.key === "Enter") {
      e.preventDefault();
      lastKeyTs = 0;
      snap = engine.skip_lesson();
      renderAll();
      return;
    }

    if (e.code) {
      pressedKeys.add(e.code);
    }

    let tick = null;
    if (e.key === "Backspace") {
      e.preventDefault();
      tick = engine.on_backspace(Boolean(e.ctrlKey));
    } else if (e.key === "Enter") {
      e.preventDefault();
      const now = Date.now();
      const dt = lastKeyTs > 0 ? Math.max(1, now - lastKeyTs) : 0;
      lastKeyTs = now;
      tick = engine.on_char(now, " ", dt);
    } else if (e.key.length === 1 && !e.ctrlKey) {
      e.preventDefault();
      const now = Date.now();
      const dt = lastKeyTs > 0 ? Math.max(1, now - lastKeyTs) : 0;
      lastKeyTs = now;
      tick = engine.on_char(now, e.key, dt);
    } else {
      renderKeyboard();
      return;
    }

    if (tick) {
      playFeedbackSound(tick.feedback, ctx.getSettings().sound_enabled);
      if (tick.completed) {
        lastKeyTs = 0;
        if (tick.new_result) {
          ctx.recordResult(tick.new_result);
          const s = ctx.getSettings();
          const spd = formatSpeed(
            (tick.new_result.length / (tick.new_result.time_ms / 1000)) * 60,
            s.speed_unit
          );
          const acc = (((tick.new_result.length - tick.new_result.errors) / tick.new_result.length) * 100).toFixed(1);
          ctx.toast(`Lesson complete — ${spd}${unitLabel(s.speed_unit)} · ${acc}% accuracy`);
        }
        snap = tick.snapshot || engine.snapshot();
        renderAll();
      } else {
        snap.chars = tick.chars;
        snap.next_combo = tick.next_combo;
        snap.shift_combo_needed = tick.shift_combo_needed;
        flowEl.innerHTML = renderCharsHtml(snap.chars, ctx.getSettings().whitespace_style || "bullet");
        renderKeyboard();
      }
    }
  }

  function onKeyUp(e) {
    if (e.code && pressedKeys.has(e.code)) {
      pressedKeys.delete(e.code);
      if (isFocused) renderKeyboard();
    }
  }

  cardEl.addEventListener("keydown", onKeyDown);
  cardEl.addEventListener("keyup", onKeyUp);

  renderAll();

  return {
    onSettingsChanged(newSettings) {
      const prev = snap.settings;
      const engineChanged =
        !prev ||
        prev.layout !== newSettings.layout ||
        prev.target_speed_cpm !== newSettings.target_speed_cpm ||
        prev.speed_unit !== newSettings.speed_unit ||
        prev.length_factor !== newSettings.length_factor ||
        prev.natural_words !== newSettings.natural_words ||
        prev.keyboard_order !== newSettings.keyboard_order ||
        prev.alphabet_size !== newSettings.alphabet_size ||
        prev.recover_keys !== newSettings.recover_keys ||
        prev.capitals !== newSettings.capitals ||
        prev.punctuators !== newSettings.punctuators ||
        prev.stop_on_error !== newSettings.stop_on_error ||
        prev.forgive_errors !== newSettings.forgive_errors;

      if (engineChanged) {
        lastKeyTs = 0;
        snap = engine.update_settings(JSON.stringify(newSettings));
        renderAll();
      } else {
        snap.settings = newSettings;
        cardEl.className = `free-section free-section-text caret-${newSettings.caret_style || "underline"}${isFocused ? " focused" : ""}`;
        flowEl.innerHTML = renderCharsHtml(snap.chars, newSettings.whitespace_style || "bullet");
        applyModesAndPositions();
        renderKeyboard();
      }
    },
    destroy() {
      window.removeEventListener("keydown", onWindowKeyDown);
      cardEl.removeEventListener("keydown", onKeyDown);
      cardEl.removeEventListener("keyup", onKeyUp);
    },
  };
}
