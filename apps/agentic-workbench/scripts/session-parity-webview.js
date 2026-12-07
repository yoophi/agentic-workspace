// Loaded only by the loopback dev server in session-parity.mjs.
const headers = { "x-aw-parity": "__PARITY_KEY__" };
const sleep = ms => new Promise(resolve => setTimeout(resolve, ms));
async function read(name) {
  const response = await fetch("/__aw_parity/" + name, { headers });
  if (response.status === 404) return null;
  if (!response.ok) throw new Error(name + " read returned " + response.status);
  return response.json();
}
async function save(name, value) {
  const response = await fetch("/__aw_parity/" + name, { headers, method: "POST", body: JSON.stringify(value) });
  if (!response.ok) throw new Error(name + " write returned " + response.status);
}
async function waitFor(fn, description, timeout = 60000) {
  const until = Date.now() + timeout;
  do {
    const result = await fn();
    if (result) return result;
    await sleep(100);
  } while (Date.now() < until);
  throw new Error("Timed out waiting for " + description);
}
const buttons = (el = document) => [...el.querySelectorAll("button")];
const conversation = () => document.querySelector('textarea[aria-label="CLI 세션 프롬프트"]')?.closest('[role="dialog"]');
const pending = () => document.querySelector('button[data-option-id="allow"]');
const rows = () => [...conversation().querySelectorAll("div.absolute.left-0.right-0")].map(el => el.textContent.trim());
const messages = () => rows().filter(row => row.includes("from tui") || row.includes("from desktop"));
const expectedPrompts = ["from tui", "from desktop"];
const native = window.__TAURI_INTERNALS__;
async function openRun(desired) {
  await waitFor(async () => {
    const benches = await native.invoke("window_worktree_benches");
    const runs = benches.filter(bench => bench.owner === "local:owner").flatMap(bench => bench.runs);
    const index = runs.findIndex(run => run.runId === desired);
    const choices = buttons().filter(btn => btn.textContent.includes("CLI 세션 열기"));
    if (index < 0 || choices.length !== runs.length) return false;
    choices[index].click();
    const dialog = await waitFor(conversation, "opening CLI dialog", 5000);
    if (dialog.textContent.includes(desired)) return true;
    // The previous run and its replacement may have the same label. Wait for the worktree list to refresh.
    dialog.querySelector('[data-slot="dialog-close"]').click();
    await sleep(600);
    return false;
  }, "CLI row " + desired);
  await waitFor(() => conversation()?.textContent.includes(desired), "CLI dialog for target run");
}
async function verify() {
  if (!native) throw new Error("Missing native Tauri bridge");
  const ready = await waitFor(() => read("client-ready"), "TUI run");
  if (native.metadata.currentWindow.label === "main") {
    if (sessionStorage.getItem("aw-parity-opened")) return;
    sessionStorage.setItem("aw-parity-opened", "true");
    await native.invoke("open_worktree_window", {
      projectId: ready.projectId, projectName: "Session parity", worktreePath: ready.cwd, mode: "window",
    });
    return;
  }
  const layout = await native.invoke("get_worktree_workspace_layout", { workingDirectory: ready.cwd });
  if (layout?.panelWidthsPx.files !== 210) throw new Error("Saved workspace width did not load");
  const resumedAtLaunch = await read("resume-ready");
  if (resumedAtLaunch) return verifyResumed(resumedAtLaunch);
  await openRun(ready.runId);
  await waitFor(() => read("tui-sent"), "TUI submitted first prompt");
  await waitFor(() => pending() && messages().some(row => row.includes("echo:from tui")), "prompt, agent echo and permission");
  await save("desktop-progress", { stage: "permission shown", native: native.metadata.currentWindow.label });
  const before = sessionStorage.getItem("aw-parity-before");
  if (!before) {
    const displayed = rows();
    sessionStorage.setItem("aw-parity-before", JSON.stringify(displayed));
    await save("desktop-before-reload", { runId: ready.runId, rows: displayed, permissionPending: true });
    location.reload();
    return;
  }
  if (JSON.stringify(rows()) !== before) throw new Error("Reattached transcript differs from before reload");
  await save("desktop-progress", { stage: "about to answer", rows: rows() });
  pending().click();
  await save("desktop-progress", { stage: "answered", rows: rows() });
  await waitFor(() => !pending(), "first permission resolved");
  await save("desktop-first-resolved", { runId: ready.runId });
  await waitFor(() => read("tui-first-resolved"), "TUI observed first resolution");
  const textarea = conversation().querySelector("textarea");
  Object.getOwnPropertyDescriptor(HTMLTextAreaElement.prototype, "value").set.call(textarea, "from desktop");
  textarea.dispatchEvent(new Event("input", { bubbles: true }));
  const send = await waitFor(() => buttons(conversation()).find(btn => btn.textContent === "보내기" && !btn.disabled), "enabled desktop submit");
  send.click();
  await waitFor(() => pending() && messages().some(row => row.includes("echo:from desktop")), "desktop echo and permission");
  await save("desktop-sent", { text: "from desktop", runId: ready.runId });
  await waitFor(() => read("tui-second-resolved"), "TUI resolved second permission");
  await waitFor(() => !pending(), "desktop cleared second permission");
  const rendered = messages();
  const expected = ["from tui", "echo:from tui", "from desktop", "echo:from desktop"];
  if (rendered.length !== expected.length || !rendered.every((row, index) => row.endsWith(expected[index]))) {
    throw new Error("Unexpected message rows: " + JSON.stringify(rendered));
  }
  await save("desktop-verified", { runId: ready.runId, rendered, reattached: true, permissionCleared: true, rows: rows() });
  conversation().querySelector('[data-slot="dialog-close"]').click();
  await waitFor(() => read("resume-ready"), "resumed TUI run");
  // Reattach after the old run ends so the worktree list is fetched for this open, just as for a late reader.
  location.reload();
}
async function verifySessionTabs() {
  const tablist = await waitFor(() => document.querySelector('[role="tablist"][aria-label="Agent panels"]'), "session tabs");
  const tabs = () => [...tablist.querySelectorAll('[role="tab"]')];
  const activePanel = () => {
    const panels = [...document.querySelectorAll('[role="tabpanel"]')].filter(el => el.getClientRects().length);
    return panels.length === 1 && panels[0];
  };
  const primary = await waitFor(activePanel, "one visible agent panel");
  const input = primary.querySelector('textarea[placeholder="선택한 worktree에서 실행할 작업을 입력하세요."]');
  const prompt = "ordinary desktop tab";
  Object.getOwnPropertyDescriptor(HTMLTextAreaElement.prototype, "value").set.call(input, prompt);
  input.dispatchEvent(new Event("input", { bubbles: true }));
  document.querySelector('button[aria-label="Extra agent panel 추가"]').click();
  await waitFor(() => tabs().length === 2 && activePanel() && activePanel() !== primary, "new active tab");
  tabs()[0].click();
  await waitFor(() => activePanel() === primary && input.value === prompt, "restored primary draft");
  tablist.querySelector('button[aria-label$=" 닫기"]').click();
  await waitFor(() => tabs().length === 1 && activePanel() === primary, "closed extra tab");
  const run = await waitFor(() => buttons(primary).find(btn => btn.textContent.trim() === "Run" && !btn.disabled), "ready to start");
  run.click();
  const allow = await waitFor(pending, "ordinary tab permission");
  allow.click();
  await waitFor(() => !pending() && primary.textContent.includes(prompt), "ordinary tab conversation");
}
async function verifyResumed(resumed) {
  await save("desktop-progress", { stage: "opening resumed", runId: resumed.runId });
  await openRun(resumed.runId);
  await save("desktop-progress", { stage: "resumed run open", rows: rows() });
  await waitFor(() => messages().filter(row => expectedPrompts.includes(row)).length >= 2, "restored prompts");
  const restored = messages().filter(row => expectedPrompts.includes(row));
  if (JSON.stringify(restored) !== JSON.stringify(expectedPrompts)) throw new Error("Duplicate or reordered user history");
  const resumedRows = rows();
  conversation().querySelector('[data-slot="dialog-close"]').click();
  await verifySessionTabs();
  await save("resume-confirmed", { runId: resumed.runId, restored, rows: resumedRows, sessionTabsVerified: true });
}
verify().catch(async error => {
  const detail = { source: "native-webview", error: String(error), route: location.hash,
    label: native?.metadata.currentWindow.label, dialogs: [...document.querySelectorAll('[role="dialog"]')].map(d => d.textContent.slice(0, 1000)),
    buttons: buttons().map(b => b.textContent.trim()).filter(Boolean).slice(0, 55) };
  await save("error", detail);
});
