// Companion to apps/aw-tui/tests/session_smoke.py. Start both with the same AW_PARITY_DIR.
// Build a debug binary with TAURI_CONFIG='{"identifier":"com.yoophi.aw-parity-<unique>"}'
// and pass AW_PARITY_IDENTIFIER and AW_PARITY_BINARY when launching this script. The TUI
// smoke starts the server under ~/Library/Application Support/$AW_PARITY_IDENTIFIER
// (AW_PARITY_DATA_DIR). Use a fresh identifier so no existing user state is touched.
import { createServer } from "vite";
import { mkdir, readFile, realpath, rename, writeFile } from "node:fs/promises";
import { randomUUID } from "node:crypto";
import { homedir } from "node:os";
import { basename, dirname, join, resolve } from "node:path";
import { spawn } from "node:child_process";
import { fileURLToPath } from "node:url";

const dir = process.env.AW_PARITY_DIR;
const identifier = process.env.AW_PARITY_IDENTIFIER;
const binary = process.env.AW_PARITY_BINARY;
if (!dir || !binary || !/^com\.yoophi\.aw-parity-[a-z0-9-]+$/.test(identifier ?? "")) {
  throw new Error("Set AW_PARITY_DIR, AW_PARITY_IDENTIFIER and AW_PARITY_BINARY for an isolated debug build");
}
const root = fileURLToPath(new URL("../", import.meta.url));
const key = randomUUID();
const reads = new Set(["client-ready", "tui-sent", "tui-first-resolved", "tui-second-resolved", "resume-ready", "error"]);
const writes = new Set(["desktop-sent", "desktop-verified", "resume-confirmed", "desktop-before-reload", "desktop-first-resolved", "desktop-progress", "error"]);
const read = async name => JSON.parse(await readFile(join(dir, name + ".json"), "utf8"));
async function save(name, value) {
  const path = join(dir, name + ".json");
  const tmp = path + "." + randomUUID();
  await writeFile(tmp, JSON.stringify(value, null, 2), { mode: 0o600 });
  await rename(tmp, path);
}
const server = await createServer({
  root, configFile: join(root, "vite.config.ts"),
  server: { host: "localhost", port: 1420, strictPort: true },
  plugins: [{
    name: "native-session-parity-probe",
    transformIndexHtml() {
      return [{ tag: "script", attrs: { type: "module", src: "/__aw_parity/probe.js" }, injectTo: "body" }];
    },
    configureServer(dev) {
      dev.middlewares.use(async (req, res, next) => {
        const name = req.url?.split("?")[0].replace(/^\/__aw_parity\//, "");
        if (!req.url?.startsWith("/__aw_parity/")) return next();
        try {
          res.setHeader("cache-control", "no-store");
          if (name === "probe.js" && req.method === "GET") {
            console.log(new Date().toISOString(), "loading probe");
            res.setHeader("content-type", "text/javascript");
            res.end((await readFile(new URL("./session-parity-webview.js", import.meta.url), "utf8"))
              .replace("__PARITY_KEY__", key));
            return;
          }
          if (req.headers["x-aw-parity"] !== key) { res.writeHead(403).end(); return; }
          if (req.method === "GET" && reads.has(name)) {
            res.setHeader("content-type", "application/json");
            res.end(JSON.stringify(await read(name)));
          } else if (req.method === "POST" && writes.has(name)) {
            let body = "";
            for await (const chunk of req) {
              body += chunk;
              if (body.length > 24000) throw new Error("Probe report too large");
            }
            await save(name, JSON.parse(body));
            console.log(new Date().toISOString(), name);
            res.end("ok");
          } else res.writeHead(405).end();
        } catch (e) {
          res.writeHead(e.code === "ENOENT" ? 404 : 500).end();
        }
      });
    },
  }],
});
const appData = join(homedir(), "Library/Application Support", identifier);
const sleep = ms => new Promise(resolve => setTimeout(resolve, ms));
async function waitMarker(names, seconds) {
  const until = Date.now() + seconds * 1000;
  while (Date.now() < until) {
    for (const name of [...names, "error"]) {
      try {
        const data = await read(name);
        if (name === "error") throw new Error(JSON.stringify(data));
        return data;
      } catch (err) { if (err.code !== "ENOENT") throw err; }
    }
    await sleep(150);
  }
  throw new Error("Timeout waiting for " + names.join(", "));
}
let child;
try {
  await mkdir(dir, { recursive: true });
  await server.listen();
  const ready = await waitMarker(["client-ready"], 180);
  const data = resolve(ready.descriptorPath, "../../..");
  if (basename(ready.descriptorPath) !== "server.json" || basename(dirname(ready.descriptorPath)) !== "server") {
    throw new Error("Unexpected isolated descriptor path");
  }
  if (await realpath(data) !== await realpath(appData)) {
    throw new Error("Start the isolated server in the app data directory for AW_PARITY_IDENTIFIER");
  }
  child = spawn(binary, [], { stdio: "inherit", env: { ...process.env, AW_WORKBENCH_MODE: "external" } });
  const prematureExit = new Promise((_, reject) => {
    child.once("error", reject);
    child.once("exit", (code, signal) => reject(new Error("Tauri exited: " + (signal ?? code))));
  });
  await Promise.race([waitMarker(["resume-confirmed"], 240), prematureExit]);
} catch (error) {
  try { await read("error"); } catch { await save("error", { source: "desktop-launcher", error: String(error) }); }
  process.exitCode = 1;
} finally {
  child?.kill("SIGTERM");

  await server.close();
}
