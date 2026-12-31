import init from "/pkg/keybr_wasm.js";
import { mountPractice } from "./practice.js";
import { mountProfile } from "./profile.js";
import { DEFAULT_SETTINGS, FONT_OPTIONS, initSettingsModal } from "./settings-modal.js";
import { mountTypingTest } from "./typing-test.js";

const LS_SETTINGS_KEY = "keybr.rs.settings";
const LS_RESULTS_KEY = "keybr.rs.results";

let profileId = null;
let hasServer = false;
let settings = { ...DEFAULT_SETTINGS };
let results = [];
let activeView = null;

function toast(msg) {
  const host = document.getElementById("toast-container");
  const el = document.createElement("div");
  el.className = "toast";
  el.textContent = msg;
  host.appendChild(el);
  setTimeout(() => {
    el.remove();
  }, 3200);
}

function saveLocalBackup() {
  try {
    localStorage.setItem(LS_SETTINGS_KEY, JSON.stringify(settings));
    localStorage.setItem(LS_RESULTS_KEY, JSON.stringify(results));
  } catch {}
}

function applyVisualSettings() {
  const root = document.documentElement;
  const allowed = ["dark", "chocolate", "midnight", "light"];
  const theme = allowed.includes(settings.theme) ? settings.theme : "dark";
  root.setAttribute("data-theme", theme);

  const fontDef = FONT_OPTIONS.find((f) => f.id === settings.font_family) || FONT_OPTIONS[0];
  root.style.setProperty("--typing-font", fontDef.css);
  root.style.setProperty("--text-scale", String(settings.text_scale || 1));
  root.style.setProperty("--kb-scale", String(settings.keyboard_scale || 1));
}

async function persistSettings(nextSettings) {
  settings = { ...settings, ...nextSettings };
  saveLocalBackup();
  applyVisualSettings();
  if (activeView?.onSettingsChanged) {
    activeView.onSettingsChanged(settings);
  }
  if (!hasServer) return;
  try {
    await fetch("/api/settings", {
      method: "PUT",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify(settings),
    });
  } catch {}
}

async function recordResult(record) {
  results.push(record);
  saveLocalBackup();
  if (!hasServer) return;
  try {
    await fetch("/api/results", {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify(record),
    });
  } catch {}
}

async function importResults(records) {
  if (!hasServer) {
    const existing = new Set(results.map((r) => `${r.time_stamp_ms}:${r.length}:${r.time_ms}`));
    for (const r of records) {
      if (r && typeof r.time_stamp_ms === "number" && typeof r.length === "number") {
        const key = `${r.time_stamp_ms}:${r.length}:${r.time_ms}`;
        if (!existing.has(key)) {
          existing.add(key);
          results.push(r);
        }
      }
    }
    results.sort((a, b) => a.time_stamp_ms - b.time_stamp_ms);
    saveLocalBackup();
    return;
  }
  const res = await fetch("/api/import", {
    method: "POST",
    headers: { "Content-Type": "application/json" },
    body: JSON.stringify(records),
  });
  if (!res.ok) throw new Error("Server rejected import");
  const fresh = await fetch("/api/results");
  if (fresh.ok) {
    results = await fresh.json();
    saveLocalBackup();
  }
}

async function clearAllResults() {
  results = [];
  saveLocalBackup();
  if (!hasServer) return;
  await fetch("/api/results", { method: "DELETE" });
}

function routeNameFromPath(pathname) {
  if (pathname.startsWith("/typing-test")) return "typing-test";
  if (pathname.startsWith("/profile")) return "profile";
  return "practice";
}

function navigate(route, push = true) {
  if (push) {
    history.pushState({}, "", `/${route}`);
  }
  document.querySelectorAll(".side-link[data-nav]").forEach((el) => {
    el.classList.toggle("active", el.dataset.nav === route);
  });

  if (activeView?.destroy) {
    activeView.destroy();
    activeView = null;
  }

  const main = document.getElementById("app-main");
  const ctx = {
    getProfileId: () => profileId,
    isServerBacked: () => hasServer,
    getSettings: () => settings,
    getResults: () => results,
    updateSettings: (patch) => persistSettings(patch),
    recordResult,
    importResults,
    clearAllResults,
    toast,
  };

  if (route === "typing-test") {
    activeView = mountTypingTest(main, ctx);
  } else if (route === "profile") {
    activeView = mountProfile(main, ctx);
  } else {
    activeView = mountPractice(main, ctx);
  }
}

async function main() {
  await init();

  try {
    const lsSet = localStorage.getItem(LS_SETTINGS_KEY);
    if (lsSet) settings = { ...DEFAULT_SETTINGS, ...JSON.parse(lsSet) };
    const lsRes = localStorage.getItem(LS_RESULTS_KEY);
    if (lsRes) results = JSON.parse(lsRes);
  } catch {}

  try {
    const resp = await fetch("/api/bootstrap");
    const ct = resp.headers.get("content-type") || "";
    if (resp.ok && ct.includes("application/json")) {
      const data = await resp.json();
      hasServer = true;
      profileId = data.profile_id;
      if (data.settings) {
        settings = { ...DEFAULT_SETTINGS, ...data.settings };
      } else {
        await fetch("/api/settings", {
          method: "PUT",
          headers: { "Content-Type": "application/json" },
          body: JSON.stringify(settings),
        });
      }
      if (Array.isArray(data.results) && data.results.length > 0) {
        results = data.results;
      } else if (results.length > 0) {
        await fetch("/api/import", {
          method: "POST",
          headers: { "Content-Type": "application/json" },
          body: JSON.stringify(results),
        });
      }
      saveLocalBackup();
    }
  } catch {}

  applyVisualSettings();

  const sidebar = document.getElementById("sidebar");
  document.getElementById("btn-sidebar-toggle").addEventListener("click", () => {
    sidebar.classList.toggle("collapsed");
  });

  document.getElementById("btn-theme-toggle").addEventListener("click", () => {
    const order = ["dark", "chocolate", "midnight", "light"];
    const idx = order.indexOf(settings.theme);
    const next = order[(idx + 1) % order.length];
    persistSettings({ theme: next });
    const labels = {
      dark: "Charcoal (Keybr)",
      chocolate: "Warm Cocoa",
      midnight: "Deep Slate",
      light: "Warm Paper",
    };
    toast(`Theme: ${labels[next]}`);
  });

  document.getElementById("btn-text-cycle").addEventListener("click", () => {
    const steps = [0.85, 1.0, 1.2, 1.4];
    const cur = settings.text_scale || 1.0;
    const idx = steps.findIndex((v) => v > cur + 0.05);
    const next = idx >= 0 ? steps[idx] : steps[0];
    persistSettings({ text_scale: next });
    toast(`Text size: ${Math.round(next * 100)}%`);
  });

  document.getElementById("btn-fullscreen").addEventListener("click", () => {
    if (!document.fullscreenElement) {
      document.documentElement.requestFullscreen?.().catch(() => {});
    } else {
      document.exitFullscreen?.().catch(() => {});
    }
  });

  initSettingsModal({
    getSettings: () => settings,
    onUpdate: (next) => persistSettings(next),
    onReset: (next) => persistSettings(next),
  });

  const helpBackdrop = document.getElementById("help-backdrop");
  if (helpBackdrop) {
    const closeHelp = () => helpBackdrop.classList.add("hidden");
    document.getElementById("btn-close-help")?.addEventListener("click", closeHelp);
    document.getElementById("btn-done-help")?.addEventListener("click", closeHelp);
    helpBackdrop.addEventListener("click", (e) => {
      if (e.target === helpBackdrop) closeHelp();
    });
  }

  document.querySelectorAll("[data-nav]").forEach((el) => {
    el.addEventListener("click", (e) => {
      e.preventDefault();
      navigate(el.dataset.nav, true);
    });
  });

  window.addEventListener("popstate", () => {
    navigate(routeNameFromPath(location.pathname), false);
  });

  window.addEventListener("keydown", (e) => {
    if (e.key === "Escape") {
      document.getElementById("settings-backdrop")?.classList.add("hidden");
      document.getElementById("help-backdrop")?.classList.add("hidden");
    }
  });

  navigate(routeNameFromPath(location.pathname), false);
}

main();
