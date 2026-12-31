import { WasmTypingTest } from "/pkg/keybr_wasm.js";
import { playFeedbackSound } from "./audio.js";
import {
  formatDurationMs,
  formatSpeed,
  renderBarChartSvg,
  renderCharsHtml,
  renderLineChartSvg,
  unitLabel,
} from "./charts.js";

const DEFAULT_TEST_CONFIG = {
  source: "common-words",
  duration: { type: "time", value: 15000 },
  word_list_size: 1000,
  book_paragraph: 0,
  text_input: {
    stop_on_error: true,
    forgive_errors: true,
    space_skips_words: false,
  },
};

export function mountTypingTest(container, ctx) {
  const s = ctx.getSettings();
  let config = {
    ...DEFAULT_TEST_CONFIG,
    text_input: {
      stop_on_error: s.stop_on_error,
      forgive_errors: s.forgive_errors,
      space_skips_words: s.space_skips_words,
    },
  };

  let test = new WasmTypingTest(
    JSON.stringify(config),
    Math.floor(Math.random() * 0xffffffff)
  );
  let snap = test.snapshot();
  let isFocused = false;
  let lastKeyTs = 0;
  let startedAtMs = 0;
  let timerId = null;

  function render() {
    if (snap.completed && snap.report) {
      renderReport(snap.report);
      return;
    }
    renderTestScreen();
  }

  function durationKey() {
    return `${config.duration.type}:${config.duration.value}`;
  }

  function renderTestScreen() {
    const cur = ctx.getSettings();
    const unit = cur.speed_unit;
    container.innerHTML = `
      <div class="page-wrap">
      <div class="toolbar-card">
        <div class="control-group">
          <span class="control-label">Text:</span>
          <select id="tt-source">
            <option value="common-words" ${config.source === "common-words" ? "selected" : ""}>Common English Words</option>
            <option value="pseudo-words" ${config.source === "pseudo-words" ? "selected" : ""}>Phonetic Pseudo-words</option>
            <option value="book" ${config.source === "book" ? "selected" : ""}>Alice in Wonderland</option>
          </select>
          ${
            config.source === "common-words"
              ? `<select id="tt-word-size" title="Word list size">
                  ${[100, 250, 500, 1000]
                    .map((n) => `<option value="${n}" ${config.word_list_size === n ? "selected" : ""}>Top ${n}</option>`)
                    .join("")}
                </select>`
              : ""
          }
        </div>
        <div class="control-group">
          <span class="control-label">Duration:</span>
          <select id="tt-duration">
            <option value="time:15000" ${durationKey() === "time:15000" ? "selected" : ""}>15 seconds</option>
            <option value="time:30000" ${durationKey() === "time:30000" ? "selected" : ""}>30 seconds</option>
            <option value="time:60000" ${durationKey() === "time:60000" ? "selected" : ""}>60 seconds</option>
            <option value="length:100" ${durationKey() === "length:100" ? "selected" : ""}>100 characters</option>
            <option value="length:500" ${durationKey() === "length:500" ? "selected" : ""}>500 characters</option>
            <option value="length:1000" ${durationKey() === "length:1000" ? "selected" : ""}>1000 characters</option>
          </select>
          <button id="tt-restart" type="button">Restart</button>
        </div>
      </div>

      <section id="tt-card" class="typing-canvas caret-${cur.caret_style || "underline"}" tabindex="0">
        <div class="chart-header" style="margin-bottom:0.7rem">
          <span id="tt-live-stats" class="metric-v" style="font-variant-numeric:tabular-nums">
            0.0 ${unitLabel(unit)} · 0 chars
          </span>
          <span class="control-label">Hold &amp; scroll to zoom · Timer starts on first keystroke</span>
        </div>
        <div id="tt-lines" class="test-lines"></div>
        <div class="progress-bar-track"><div id="tt-progress-fill" class="progress-bar-fill"></div></div>
        <div id="tt-focus-overlay" class="activate-pill">Click here to focus &amp; start the typing test</div>
      </section>
      </div>
    `;

    const cardEl = container.querySelector("#tt-card");
    const linesEl = container.querySelector("#tt-lines");
    const overlayEl = container.querySelector("#tt-focus-overlay");
    const liveEl = container.querySelector("#tt-live-stats");
    const fillEl = container.querySelector("#tt-progress-fill");

    function paintLines() {
      const ws = ctx.getSettings().whitespace_style || "bullet";
      linesEl.innerHTML = snap.lines
        .map((line, i) => {
          const dim = i !== snap.active_line ? " dim" : "";
          return `<div class="test-line${dim}">${renderCharsHtml(line.chars, ws)}</div>`;
        })
        .join("");
      updateProgressUi();
    }

    function updateProgressUi() {
      const u = ctx.getSettings().speed_unit;
      let elapsedMs = snap.progress.time_ms;
      let pct = snap.progress.progress * 100;
      if (startedAtMs > 0 && config.duration.type === "time") {
        elapsedMs = Date.now() - startedAtMs;
        pct = Math.min(100, (elapsedMs / config.duration.value) * 100);
        if (elapsedMs >= config.duration.value && !snap.completed) {
          finishByTimeout();
          return;
        }
      }
      const liveSpeed =
        elapsedMs > 0 && snap.progress.length > 0
          ? (snap.progress.length / (elapsedMs / 1000)) * 60
          : snap.progress.speed_cpm;
      const remLabel =
        config.duration.type === "time"
          ? `${Math.max(0, (config.duration.value - elapsedMs) / 1000).toFixed(1)}s left`
          : `${snap.progress.length} / ${config.duration.value} chars`;
      liveEl.textContent = `${formatSpeed(liveSpeed, u)} ${unitLabel(u)} · ${remLabel}`;
      fillEl.style.width = `${Math.min(100, pct).toFixed(1)}%`;
    }

    function stopTimer() {
      if (timerId != null) {
        clearInterval(timerId);
        timerId = null;
      }
    }

    function startTimer() {
      stopTimer();
      if (config.duration.type === "time") {
        timerId = setInterval(updateProgressUi, 80);
      }
    }

    function finishByTimeout() {
      stopTimer();
      const now = startedAtMs + config.duration.value;
      const tick = test.on_char(now, " ", 0);
      snap = tick;
      if (!snap.completed) {
        snap = {
          ...snap,
          completed: true,
          report: {
            stats: {
              time_ms: config.duration.value,
              length: snap.progress.length,
              errors: 0,
              accuracy: 1,
              speed_cpm: (snap.progress.length / (config.duration.value / 1000)) * 60,
            },
            steps: [],
            speed_percentile: null,
            accuracy_percentile: null,
            rolling_speed: [],
          },
        };
      }
      render();
    }

    function restart() {
      stopTimer();
      startedAtMs = 0;
      lastKeyTs = 0;
      snap = test.reconfigure(
        JSON.stringify(config),
        Math.floor(Math.random() * 0xffffffff)
      );
      paintLines();
      cardEl.focus();
    }

    let ttPressing = false;
    cardEl.addEventListener("pointerdown", (e) => {
      if (e.button === 0) ttPressing = true;
    });
    const ttEnd = () => { ttPressing = false; };
    cardEl.addEventListener("pointerup", ttEnd);
    cardEl.addEventListener("pointercancel", ttEnd);
    cardEl.addEventListener(
      "wheel",
      (e) => {
        if (!ttPressing && !e.ctrlKey && !e.altKey) return;
        e.preventDefault();
        const c = ctx.getSettings().text_scale || 1;
        const step = e.deltaY < 0 ? 0.06 : -0.06;
        const next = Math.max(0.65, Math.min(1.85, Number((c + step).toFixed(2))));
        if (next !== c) ctx.updateSettings({ text_scale: next });
      },
      { passive: false }
    );

    container.querySelector("#tt-source").addEventListener("change", (e) => {
      config.source = e.target.value;
      restart();
      render();
    });
    const wordSizeEl = container.querySelector("#tt-word-size");
    if (wordSizeEl) {
      wordSizeEl.addEventListener("change", (e) => {
        config.word_list_size = Number(e.target.value);
        restart();
      });
    }
    container.querySelector("#tt-duration").addEventListener("change", (e) => {
      const [type, val] = e.target.value.split(":");
      config.duration = { type, value: Number(val) };
      restart();
    });
    container.querySelector("#tt-restart").addEventListener("click", restart);

    cardEl.addEventListener("focus", () => {
      isFocused = true;
      cardEl.classList.add("focused");
      overlayEl.style.display = "none";
    });
    cardEl.addEventListener("blur", () => {
      isFocused = false;
      cardEl.classList.remove("focused");
      overlayEl.style.display = "flex";
    });
    cardEl.addEventListener("click", () => cardEl.focus());

    cardEl.addEventListener("keydown", (e) => {
      if (!isFocused || e.metaKey || e.altKey || e.ctrlKey) return;
      if (e.key === "Escape") {
        e.preventDefault();
        restart();
        return;
      }
      let tick = null;
      if (e.key === "Backspace") {
        e.preventDefault();
        tick = test.on_backspace(false);
      } else if (e.key === "Enter" || e.key.length === 1) {
        e.preventDefault();
        const now = Date.now();
        if (startedAtMs === 0) {
          startedAtMs = now;
          startTimer();
        }
        const dt = lastKeyTs > 0 ? Math.max(1, now - lastKeyTs) : 0;
        lastKeyTs = now;
        const ch = e.key === "Enter" ? " " : e.key;
        tick = test.on_char(now, ch, dt);
      } else {
        return;
      }

      if (tick) {
        playFeedbackSound(tick.feedback, ctx.getSettings().sound_enabled);
        snap = tick;
        if (tick.completed) {
          stopTimer();
          render();
        } else {
          paintLines();
        }
      }
    });

    paintLines();
    cardEl.focus();
  }

  function renderReport(report) {
    const s = ctx.getSettings();
    const u = unitLabel(s.speed_unit);
    const { stats, speed_percentile, accuracy_percentile, rolling_speed, steps } = report;

    const factor = s.speed_unit === "cpm" ? 1 : s.speed_unit === "wps" ? 1 / 300 : s.speed_unit === "cps" ? 1 / 60 : 0.2;
    const rollPoints = (rolling_speed || []).map(([t, cpm], i) => ({
      x: Number(t.toFixed(1)) || i + 1,
      y: cpm * factor,
    }));

    const buckets = [0, 0, 0, 0, 0, 0, 0];
    for (const st of steps || []) {
      if (st.time_to_type_ms > 0) {
        const idx = Math.min(6, Math.floor(st.time_to_type_ms / 100));
        buckets[idx]++;
      }
    }
    const latencyBars = ["<100ms", "100s", "200s", "300s", "400s", "500s", "600+"].map((label, i) => ({
      label,
      value: buckets[i],
      color: i <= 2 ? "#2ca35a" : i <= 4 ? "#3d78d8" : "#c97d10",
    }));

    const pSpdTxt =
      speed_percentile != null
        ? `Faster than <strong>${(speed_percentile * 100).toFixed(1)}%</strong> of typists`
        : "";
    const pAccTxt =
      accuracy_percentile != null
        ? `More accurate than <strong>${(accuracy_percentile * 100).toFixed(1)}%</strong> of typists`
        : "";

    container.innerHTML = `
      <div class="page-wrap">
      <div class="section-grid">
        <div class="stat-card">
          <h3>Speed</h3>
          <div class="stat-big">${formatSpeed(stats.speed_cpm, s.speed_unit)} <span class="control-label">${u}</span></div>
          <div class="stat-detail">${pSpdTxt}</div>
        </div>
        <div class="stat-card">
          <h3>Accuracy</h3>
          <div class="stat-big">${(stats.accuracy * 100).toFixed(1)}%</div>
          <div class="stat-detail">${pAccTxt}</div>
        </div>
        <div class="stat-card">
          <h3>Summary</h3>
          <div class="stat-big">${stats.length} <span class="control-label">chars</span></div>
          <div class="stat-detail">
            <span>Errors: <strong>${stats.errors}</strong></span>
            <span>Time: <strong>${formatDurationMs(stats.time_ms)}</strong></span>
          </div>
        </div>
      </div>

      <div class="chart-card">
        <div class="chart-header">
          <h3>Rolling Typing Speed (${u})</h3>
        </div>
        ${renderLineChartSvg(rollPoints, { yLabel: u })}
      </div>

      <div class="chart-card">
        <div class="chart-header">
          <h3>Keystroke Latency Distribution (ms)</h3>
        </div>
        ${renderBarChartSvg(latencyBars, { unit: "keys" })}
      </div>

      <div style="display:flex; justify-content:flex-end; gap:0.6rem;">
        <button id="tt-next-btn" class="btn-accent" type="button">Next Test (Enter)</button>
      </div>
      </div>
    `;

    const next = () => {
      startedAtMs = 0;
      lastKeyTs = 0;
      snap = test.reconfigure(
        JSON.stringify(config),
        Math.floor(Math.random() * 0xffffffff)
      );
      render();
    };
    container.querySelector("#tt-next-btn").addEventListener("click", next);

    const onEnter = (e) => {
      if (e.key === "Enter") {
        window.removeEventListener("keydown", onEnter);
        next();
      }
    };
    window.addEventListener("keydown", onEnter);
  }

  render();

  return {
    onSettingsChanged(newSettings) {
      const prev = config.text_input;
      const inputChanged =
        prev.stop_on_error !== newSettings.stop_on_error ||
        prev.forgive_errors !== newSettings.forgive_errors ||
        prev.space_skips_words !== newSettings.space_skips_words;
      config.text_input = {
        stop_on_error: newSettings.stop_on_error,
        forgive_errors: newSettings.forgive_errors,
        space_skips_words: newSettings.space_skips_words,
      };
      const badge = container.querySelector("#tt-card .free-badge");
      if (badge) {
        badge.textContent = `Hold & scroll to zoom (${Math.round((newSettings.text_scale || 1) * 100)}%)`;
      }
      if (inputChanged) {
        render();
      }
    },
    destroy() {
      if (timerId != null) clearInterval(timerId);
    },
  };
}
