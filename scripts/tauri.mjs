import { spawn } from "node:child_process";
import path from "node:path";
import { fileURLToPath } from "node:url";

const args = process.argv.slice(2);
const shouldDisableDmabuf =
  process.platform === "linux" && args[0] === "dev";

const env = shouldDisableDmabuf
  ? {
      ...process.env,
      WEBKIT_DISABLE_DMABUF_RENDERER:
        process.env.WEBKIT_DISABLE_DMABUF_RENDERER || "1",
    }
  : process.env;

const scriptDir = path.dirname(fileURLToPath(import.meta.url));
const tauriCliEntry = path.resolve(
  scriptDir,
  "../node_modules/@tauri-apps/cli/tauri.js",
);

const child = spawn(process.execPath, [tauriCliEntry, ...args], {
  stdio: "inherit",
  env,
});

child.on("error", (error) => {
  console.error("Failed to launch Tauri CLI:", error);
  process.exit(1);
});

child.on("exit", (code, signal) => {
  if (signal) {
    process.kill(process.pid, signal);
    return;
  }

  process.exit(code ?? 0);
});
