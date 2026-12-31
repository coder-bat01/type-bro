import { compute_profile } from "/pkg/keybr_wasm.js";
import {
  escHtml,
  formatDurationMs,
  formatSpeed,
  renderBarChartSvg,
  renderCalendarSvg,
  renderKeyboardSvg,
  renderLineChartSvg,
  unitLabel,
} from "./charts.js";

export function mountProfile(container, ctx) {
  let smoothing = 3;
  let profileData = null;

  async function loadProfile() {
    const s = ctx.getSettings();
    if (ctx.isServerBacked()) {
      const res = await fetch(
        `/api/profile?layout=${encodeURIComponent(s.layout)}&target_speed_cpm=${encodeURIComponent(s.target_speed_cpm)}`
      );
      if (!res.ok) throw new Error("Failed to load profile");
      profileData = await res.json();
    } else {
      profileData = compute_profile(
        JSON.stringify(ctx.getResults()),
        s.layout,
        Number(s.target_speed_cpm) || 175,
        Date.now()
      );
    }
    render();
  }

  function render() {
    if (!profileData) {
      container.innerHTML = `<div class="loading-state">Loading profile analytics…</div>`;
      return;
    }
    const s = ctx.getSettings();
    const u = unitLabel(s.speed_unit);
    const factor = s.speed_unit === "cpm" ? 1 : s.speed_unit === "wps" ? 1 / 300 : s.speed_unit === "cps" ? 1 / 60 : 0.2;
    const { all_time, today, daily, lesson_keys, keyboard_keys, lessons } = profileData;

    const speedPoints = smoothSeries(
      lessons.map((l) => l.speed_cpm * factor),
      smoothing
    ).map((y, idx) => ({ x: lessons[idx].index, y }));

    const accPoints = smoothSeries(
      lessons.map((l) => l.accuracy * 100),
      smoothing
    ).map((y, idx) => ({ x: lessons[idx].index, y }));

    const keyBars = [...lesson_keys]
      .sort((a, b) => a.letter.label.localeCompare(b.letter.label))
      .map((k) => {
        const cpm = k.time_to_type ? 60_000 / k.time_to_type : 0;
        const conf = k.confidence ?? 0;
        return {
          label: k.letter.label.toUpperCase(),
          value: cpm * factor,
          color: cpm === 0 ? "var(--surface-2)" : conf >= 1 ? "#2ca35a" : conf >= 0.72 ? "#c97d10" : "#d92b2b",
        };
      });

    const heatmap = new Map();
    for (const k of lesson_keys) {
      if (k.confidence != null) {
        heatmap.set(k.letter.code_point, k.confidence);
      }
    }

    const pid = ctx.getProfileId() || "local";
    const goalMs = (s.daily_goal_min || 0) * 60_000;
    const goalPct = goalMs > 0 ? Math.min(100, Math.round((today.time_ms / goalMs) * 100)) : 0;

    container.innerHTML = `
      <div class="page-wrap">
      <div class="toolbar-card">
        <div>
          <strong>Local Profile</strong>
          <span class="control-label" style="margin-left:0.5rem">${
            ctx.isServerBacked()
              ? `ID: ${escHtml(pid.slice(0, 8))}… (saved via cookie + SQLite)`
              : "Saved locally in this browser"
          }</span>
        </div>
        <div class="control-group">
          <button id="prof-export" type="button">Export JSON</button>
          <label class="chip-btn" style="display:inline-flex;align-items:center">
            Import JSON
            <input id="prof-import" type="file" accept="application/json" style="display:none" />
          </label>
          <button id="prof-reset" class="btn-danger" type="button">Reset Progress</button>
        </div>
      </div>

      <div class="section-grid">
        <div class="stat-card">
          <h3>All-Time Summary</h3>
          <div class="stat-big">${all_time.count} <span class="control-label">lessons</span></div>
          <div class="stat-detail">
            <span>Time: <strong>${formatDurationMs(all_time.time_ms)}</strong></span>
            <span>Avg: <strong>${formatSpeed(all_time.speed.avg, s.speed_unit)} ${u}</strong></span>
            <span>Best: <strong>${formatSpeed(all_time.speed.max, s.speed_unit)} ${u}</strong></span>
            <span>Acc: <strong>${all_time.count ? (all_time.accuracy.avg * 100).toFixed(1) : "0.0"}%</strong></span>
          </div>
        </div>

        <div class="stat-card">
          <h3>Today</h3>
          <div class="stat-big">${today.count} <span class="control-label">lessons</span></div>
          <div class="stat-detail">
            <span>Time: <strong>${formatDurationMs(today.time_ms)}</strong></span>
            <span>Avg: <strong>${formatSpeed(today.speed.avg, s.speed_unit)} ${u}</strong></span>
            <span>Acc: <strong>${today.count ? (today.accuracy.avg * 100).toFixed(1) : "0.0"}%</strong></span>
          </div>
        </div>

        <div class="stat-card">
          <h3>Daily Goal</h3>
          <div class="stat-big">${goalPct}% <span class="control-label">of ${s.daily_goal_min}m</span></div>
          <div class="stat-detail">
            <span>Today practiced: <strong>${formatDurationMs(today.time_ms)}</strong></span>
          </div>
        </div>
      </div>

      <div class="chart-card">
        <div class="chart-header">
          <h3>Key Speed Progress vs Target (${formatSpeed(s.target_speed_cpm, s.speed_unit)} ${u})</h3>
        </div>
        ${renderBarChartSvg(keyBars, { targetY: s.target_speed_cpm * factor, unit: u })}
      </div>

      <div class="chart-card">
        <div class="chart-header">
          <h3>Typing Speed &amp; Accuracy Over Time</h3>
          <label class="control-label">
            Smoothing: <strong id="lbl-smooth">${smoothing}</strong>
            <input id="prof-smooth" type="range" min="1" max="15" value="${smoothing}" style="vertical-align:middle" />
          </label>
        </div>
        <div id="prof-speed-chart">
          ${renderLineChartSvg(speedPoints, {
            yLabel: u,
            targetY: s.target_speed_cpm * factor,
            secondaryPoints: accPoints,
          })}
        </div>
      </div>

      <div class="chart-card">
        <div class="chart-header">
          <h3>Keyboard Confidence Heatmap</h3>
          <span class="control-label">Red = below target · Green = target reached</span>
        </div>
        <div class="keyboard-frame" style="margin:0 auto">
          ${renderKeyboardSvg(keyboard_keys, {
            showColors: false,
            showPointers: false,
            heatmap,
          })}
        </div>
      </div>

      <div class="chart-card">
        <div class="chart-header">
          <h3>Practice Calendar (Last 26 Weeks)</h3>
          <span class="control-label">${daily.length} active day(s)</span>
        </div>
        ${renderCalendarSvg(daily)}
      </div>
      </div>
    `;

    container.querySelector("#prof-smooth").addEventListener("input", (e) => {
      smoothing = Number(e.target.value);
      container.querySelector("#lbl-smooth").textContent = String(smoothing);
      const pts = smoothSeries(
        lessons.map((l) => l.speed_cpm * factor),
        smoothing
      ).map((y, idx) => ({ x: lessons[idx].index, y }));
      const aPts = smoothSeries(
        lessons.map((l) => l.accuracy * 100),
        smoothing
      ).map((y, idx) => ({ x: lessons[idx].index, y }));
      container.querySelector("#prof-speed-chart").innerHTML = renderLineChartSvg(pts, {
        yLabel: u,
        targetY: s.target_speed_cpm * factor,
        secondaryPoints: aPts,
      });
    });

    container.querySelector("#prof-export").addEventListener("click", () => {
      const blob = new Blob([JSON.stringify(ctx.getResults(), null, 2)], {
        type: "application/json",
      });
      const url = URL.createObjectURL(blob);
      const a = document.createElement("a");
      a.href = url;
      a.download = `keybr-results-${new Date().toISOString().slice(0, 10)}.json`;
      a.click();
      URL.revokeObjectURL(url);
    });

    container.querySelector("#prof-import").addEventListener("change", async (e) => {
      const file = e.target.files?.[0];
      if (!file) return;
      try {
        const parsed = JSON.parse(await file.text());
        if (!Array.isArray(parsed)) throw new Error("Expected JSON array");
        await ctx.importResults(parsed);
        await loadProfile();
        ctx.toast("Imported results!");
      } catch (err) {
        ctx.toast(`Import failed: ${err.message}`);
      }
    });

    container.querySelector("#prof-reset").addEventListener("click", async () => {
      if (!confirm("Delete all saved typing progress for this local profile?")) return;
      await ctx.clearAllResults();
      await loadProfile();
      ctx.toast("Progress cleared");
    });
  }

  loadProfile().catch((err) => {
    container.innerHTML = `<div class="loading-state">Error: ${escHtml(err.message)}</div>`;
  });

  return {
    onSettingsChanged() {
      loadProfile();
    },
    destroy() {},
  };
}

function smoothSeries(arr, windowSize) {
  if (windowSize <= 1 || arr.length === 0) return arr;
  return arr.map((_, i) => {
    const start = Math.max(0, i - windowSize + 1);
    let sum = 0;
    for (let j = start; j <= i; j++) sum += arr[j];
    return sum / (i - start + 1);
  });
}
