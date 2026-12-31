export const FONT_OPTIONS = [
  { id: "ubuntu-mono", label: "Ubuntu Mono", css: '"Ubuntu Mono", ui-monospace, monospace' },
  { id: "roboto-mono", label: "Roboto Mono", css: '"Roboto Mono", ui-monospace, monospace' },
  { id: "jetbrains-mono", label: "JetBrains Mono", css: '"JetBrains Mono", ui-monospace, monospace' },
  { id: "ibm-plex-mono", label: "IBM Plex Mono", css: '"IBM Plex Mono", ui-monospace, monospace' },
  { id: "nunito", label: "Nunito (Sans)", css: '"Nunito", "Inter", sans-serif' },
  { id: "inter", label: "Inter (Sans)", css: '"Inter", system-ui, sans-serif' },
];

export const DEFAULT_SETTINGS = {
  layout: "en-us",
  speed_unit: "wpm",
  target_speed_cpm: 175,
  length_factor: 0.0,
  natural_words: true,
  keyboard_order: false,
  alphabet_size: 0.0,
  recover_keys: false,
  capitals: 0.0,
  punctuators: 0.0,
  repeat_words: 1,
  daily_goal_min: 30,
  stop_on_error: true,
  forgive_errors: true,
  space_skips_words: false,
  show_key_colors: true,
  show_pointers: true,
  sound_enabled: true,
  theme: "dark",
  font_family: "ubuntu-mono",
  caret_style: "underline",
  whitespace_style: "bullet",
  text_scale: 1.0,
  keyboard_scale: 1.0,
  text_x: 0,
  text_y: 0,
  kb_x: 0,
  kb_y: 0,
  layout_swapped: false,
};

export function initSettingsModal({ getSettings, onUpdate, onReset }) {
  const backdrop = document.getElementById("settings-backdrop");
  const body = document.getElementById("settings-body");
  const btnOpen = document.getElementById("btn-open-settings");
  const btnClose = document.getElementById("btn-close-settings");
  const btnDone = document.getElementById("btn-save-settings");
  const btnReset = document.getElementById("btn-reset-settings");

  function open() {
    renderBody(getSettings());
    backdrop.classList.remove("hidden");
  }

  function close() {
    backdrop.classList.add("hidden");
  }

  btnOpen.addEventListener("click", open);
  btnClose.addEventListener("click", close);
  btnDone.addEventListener("click", close);
  backdrop.addEventListener("click", (e) => {
    if (e.target === backdrop) close();
  });
  btnReset.addEventListener("click", () => {
    onReset({ ...DEFAULT_SETTINGS });
    renderBody(getSettings());
  });

  function renderBody(s) {
    const targetWpm = Math.round(s.target_speed_cpm / 5);
    body.innerHTML = `
      <div class="setting-row">
        <div class="setting-info">
          <div class="setting-title">Color Theme</div>
          <div class="setting-desc">Soft, low-glare backgrounds inspired by keybr.com.</div>
        </div>
        <div class="setting-control">
          <select id="set-theme">
            <option value="dark" ${s.theme === "dark" ? "selected" : ""}>Charcoal (Default)</option>
            <option value="chocolate" ${s.theme === "chocolate" ? "selected" : ""}>Warm Cocoa</option>
            <option value="midnight" ${s.theme === "midnight" ? "selected" : ""}>Deep Slate</option>
            <option value="light" ${s.theme === "light" ? "selected" : ""}>Warm Paper (Light)</option>
          </select>
        </div>
      </div>

      <div class="setting-row">
        <div class="setting-info">
          <div class="setting-title">Keyboard Layout</div>
          <div class="setting-desc">Physical layout &amp; key mapping for lessons and virtual keyboard.</div>
        </div>
        <div class="setting-control">
          <select id="set-layout">
            <option value="en-us" ${s.layout === "en-us" ? "selected" : ""}>English (US QWERTY)</option>
            <option value="en-uk" ${s.layout === "en-uk" ? "selected" : ""}>English (UK QWERTY)</option>
            <option value="en-colemak" ${s.layout === "en-colemak" ? "selected" : ""}>English (Colemak)</option>
            <option value="en-dvorak" ${s.layout === "en-dvorak" ? "selected" : ""}>English (Dvorak)</option>
          </select>
        </div>
      </div>

      <div class="setting-row">
        <div class="setting-info">
          <div class="setting-title">Typing Text Font &amp; Style</div>
          <div class="setting-desc">Choose the typeface, caret shape, and whitespace marker for practice &amp; tests.</div>
        </div>
        <div class="setting-control" style="flex-wrap:wrap;justify-content:flex-end">
          <select id="set-font">
            ${FONT_OPTIONS.map(
              (f) => `<option value="${f.id}" ${s.font_family === f.id ? "selected" : ""}>${f.label}</option>`
            ).join("")}
          </select>
          <select id="set-caret">
            <option value="underline" ${s.caret_style === "underline" ? "selected" : ""}>Caret: Underline</option>
            <option value="block" ${s.caret_style === "block" ? "selected" : ""}>Caret: Block</option>
            <option value="box" ${s.caret_style === "box" ? "selected" : ""}>Caret: Box</option>
            <option value="line" ${s.caret_style === "line" ? "selected" : ""}>Caret: Bar</option>
          </select>
          <select id="set-ws">
            <option value="bullet" ${s.whitespace_style === "bullet" ? "selected" : ""}>Spaces: ·</option>
            <option value="space" ${s.whitespace_style === "space" ? "selected" : ""}>Spaces: Blank</option>
          </select>
        </div>
      </div>

      <div class="setting-row">
        <div class="setting-info">
          <div class="setting-title">Text &amp; Keyboard Sizes (<span id="lbl-sizes">${Math.round((s.text_scale || 1) * 100)}% / ${Math.round((s.keyboard_scale || 1) * 100)}%</span>)</div>
          <div class="setting-desc">Resize the typing sentences and virtual keyboard independently.</div>
        </div>
        <div class="setting-control">
          <label style="font-size:0.78rem">Text <input id="set-text-scale" type="range" min="0.7" max="1.8" step="0.05" value="${s.text_scale || 1}" style="width:85px"/></label>
          <label style="font-size:0.78rem">Keys <input id="set-kb-scale" type="range" min="0.6" max="1.4" step="0.05" value="${s.keyboard_scale || 1}" style="width:85px"/></label>
        </div>
      </div>

      <div class="setting-row">
        <div class="setting-info">
          <div class="setting-title">Speed Unit &amp; Sound</div>
          <div class="setting-desc">Display speed in Words/Characters per minute and toggle keystroke audio.</div>
        </div>
        <div class="setting-control">
          <select id="set-unit">
            <option value="wpm" ${s.speed_unit === "wpm" ? "selected" : ""}>Words per minute (WPM)</option>
            <option value="cpm" ${s.speed_unit === "cpm" ? "selected" : ""}>Characters per minute (CPM)</option>
          </select>
          <label style="font-size:0.8rem"><input id="set-sound" type="checkbox" ${s.sound_enabled ? "checked" : ""}/> Sound</label>
        </div>
      </div>

      <div class="setting-row">
        <div class="setting-info">
          <div class="setting-title">Target Speed (<span id="lbl-target-wpm">${targetWpm} WPM / ${Math.round(s.target_speed_cpm)} CPM</span>)</div>
          <div class="setting-desc">Keys must reach this speed before unlocking the next letter.</div>
        </div>
        <div class="setting-control" style="min-width:220px;justify-content:flex-end">
          <input id="set-target-speed" type="range" min="75" max="750" step="5" value="${s.target_speed_cpm}" style="width:140px" />
          <input id="set-target-num" type="number" min="15" max="150" step="1" value="${targetWpm}" style="width:68px;text-align:center" />
        </div>
      </div>

      <div class="setting-row">
        <div class="setting-info">
          <div class="setting-title">Lesson Length (<span id="lbl-len">${100 + Math.round(s.length_factor * 100)} chars</span>)</div>
          <div class="setting-desc">Approximate number of characters per practice lesson.</div>
        </div>
        <div class="setting-control">
          <input id="set-length" type="range" min="0" max="1" step="0.1" value="${s.length_factor}" />
        </div>
      </div>

      <div class="setting-row">
        <div class="setting-info">
          <div class="setting-title">Daily Goal (minutes)</div>
          <div class="setting-desc">Daily practice target shown in Practice indicators (0 disables).</div>
        </div>
        <div class="setting-control">
          <input id="set-daily-goal" type="number" min="0" max="120" step="5" value="${s.daily_goal_min}" style="width:76px" />
        </div>
      </div>

      <div class="setting-row">
        <div class="setting-info">
          <div class="setting-title">Lesson Options</div>
          <div class="setting-desc">Natural words, home-row order, and recovering weak keys.</div>
        </div>
        <div class="setting-control" style="flex-wrap:wrap;justify-content:flex-end">
          <label style="font-size:0.8rem"><input id="set-natural" type="checkbox" ${s.natural_words ? "checked" : ""}/> Natural words</label>
          <label style="font-size:0.8rem"><input id="set-kb-order" type="checkbox" ${s.keyboard_order ? "checked" : ""}/> Home row first</label>
          <label style="font-size:0.8rem"><input id="set-recover" type="checkbox" ${s.recover_keys ? "checked" : ""}/> Recover keys</label>
        </div>
      </div>

      <div class="setting-row">
        <div class="setting-info">
          <div class="setting-title">Initial Alphabet Size (<span id="lbl-alpha">${Math.round(s.alphabet_size * 100)}%</span>)</div>
          <div class="setting-desc">Force extra letters into the active pool immediately.</div>
        </div>
        <div class="setting-control">
          <input id="set-alpha" type="range" min="0" max="1" step="0.05" value="${s.alphabet_size}" />
        </div>
      </div>

      <div class="setting-row">
        <div class="setting-info">
          <div class="setting-title">Typing Input Behavior</div>
          <div class="setting-desc">Pause on typo or automatically recover swapped/skipped chars.</div>
        </div>
        <div class="setting-control" style="flex-wrap:wrap;justify-content:flex-end">
          <label style="font-size:0.8rem"><input id="set-stop-error" type="checkbox" ${s.stop_on_error ? "checked" : ""}/> Stop on error</label>
          <label style="font-size:0.8rem"><input id="set-forgive" type="checkbox" ${s.forgive_errors ? "checked" : ""}/> Forgive errors</label>
        </div>
      </div>

      <div class="setting-row">
        <div class="setting-info">
          <div class="setting-title">Capitals &amp; Punctuation</div>
          <div class="setting-desc">Probability of capitalized words and punctuation marks in practice.</div>
        </div>
        <div class="setting-control">
          <label style="font-size:0.8rem">Caps <input id="set-caps" type="range" min="0" max="0.5" step="0.05" value="${s.capitals}" style="width:76px"/></label>
          <label style="font-size:0.8rem">Punct <input id="set-punct" type="range" min="0" max="0.5" step="0.05" value="${s.punctuators}" style="width:76px"/></label>
        </div>
      </div>

      <div class="setting-row" style="border-bottom:none">
        <div class="setting-info">
          <div class="setting-title">Virtual Keyboard Helpers</div>
          <div class="setting-desc">Show finger color zones and highlight the next key to press.</div>
        </div>
        <div class="setting-control">
          <label style="font-size:0.8rem"><input id="set-colors" type="checkbox" ${s.show_key_colors ? "checked" : ""}/> Finger colors</label>
          <label style="font-size:0.8rem"><input id="set-pointers" type="checkbox" ${s.show_pointers ? "checked" : ""}/> Key pointers</label>
        </div>
      </div>
    `;

    const patch = (changes) => {
      onUpdate({ ...getSettings(), ...changes });
    };

    body.querySelector("#set-theme").addEventListener("change", (e) => patch({ theme: e.target.value }));
    body.querySelector("#set-layout").addEventListener("change", (e) => patch({ layout: e.target.value }));
    body.querySelector("#set-font").addEventListener("change", (e) => patch({ font_family: e.target.value }));
    body.querySelector("#set-caret").addEventListener("change", (e) => patch({ caret_style: e.target.value }));
    body.querySelector("#set-ws").addEventListener("change", (e) => patch({ whitespace_style: e.target.value }));

    const updateSizeLbl = () => {
      const ts = Number(body.querySelector("#set-text-scale").value);
      const ks = Number(body.querySelector("#set-kb-scale").value);
      body.querySelector("#lbl-sizes").textContent = `${Math.round(ts * 100)}% / ${Math.round(ks * 100)}%`;
    };
    body.querySelector("#set-text-scale").addEventListener("input", (e) => {
      updateSizeLbl();
      patch({ text_scale: Number(e.target.value) });
    });
    body.querySelector("#set-kb-scale").addEventListener("input", (e) => {
      updateSizeLbl();
      patch({ keyboard_scale: Number(e.target.value) });
    });

    body.querySelector("#set-unit").addEventListener("change", (e) => patch({ speed_unit: e.target.value }));
    body.querySelector("#set-sound").addEventListener("change", (e) => patch({ sound_enabled: e.target.checked }));

    const targetRange = body.querySelector("#set-target-speed");
    const targetNum = body.querySelector("#set-target-num");
    targetRange.addEventListener("input", (e) => {
      const v = Number(e.target.value);
      targetNum.value = String(Math.round(v / 5));
      body.querySelector("#lbl-target-wpm").textContent = `${Math.round(v / 5)} WPM / ${v} CPM`;
      patch({ target_speed_cpm: v });
    });
    targetNum.addEventListener("change", () => {
      const wpm = Math.max(15, Math.min(150, Number(targetNum.value) || 35));
      const cpm = wpm * 5;
      targetNum.value = String(wpm);
      targetRange.value = String(cpm);
      body.querySelector("#lbl-target-wpm").textContent = `${wpm} WPM / ${cpm} CPM`;
      patch({ target_speed_cpm: cpm });
    });
    body.querySelector("#set-length").addEventListener("input", (e) => {
      const v = Number(e.target.value);
      body.querySelector("#lbl-len").textContent = `${100 + Math.round(v * 100)} chars`;
      patch({ length_factor: v });
    });
    body.querySelector("#set-daily-goal").addEventListener("change", (e) =>
      patch({ daily_goal_min: Math.max(0, Math.min(120, Number(e.target.value) || 0)) })
    );
    body.querySelector("#set-natural").addEventListener("change", (e) => patch({ natural_words: e.target.checked }));
    body.querySelector("#set-kb-order").addEventListener("change", (e) => patch({ keyboard_order: e.target.checked }));
    body.querySelector("#set-recover").addEventListener("change", (e) => patch({ recover_keys: e.target.checked }));
    body.querySelector("#set-alpha").addEventListener("input", (e) => {
      const v = Number(e.target.value);
      body.querySelector("#lbl-alpha").textContent = `${Math.round(v * 100)}%`;
      patch({ alphabet_size: v });
    });
    body.querySelector("#set-stop-error").addEventListener("change", (e) => patch({ stop_on_error: e.target.checked }));
    body.querySelector("#set-forgive").addEventListener("change", (e) => patch({ forgive_errors: e.target.checked }));
    body.querySelector("#set-caps").addEventListener("input", (e) => patch({ capitals: Number(e.target.value) }));
    body.querySelector("#set-punct").addEventListener("input", (e) => patch({ punctuators: Number(e.target.value) }));
    body.querySelector("#set-colors").addEventListener("change", (e) => patch({ show_key_colors: e.target.checked }));
    body.querySelector("#set-pointers").addEventListener("change", (e) => patch({ show_pointers: e.target.checked }));
  }

  return { open, close };
}
