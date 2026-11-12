import { spawn } from "node:child_process";
import { delimiter, dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import type { ExtensionAPI } from "@earendil-works/pi-coding-agent";

const root = dirname(dirname(fileURLToPath(import.meta.url)));

export default function (pi: ExtensionAPI) {
  const bin = join(root, "bin");
  const key =
    Object.keys(process.env).find((name) => name.toLowerCase() === "path") ??
    "PATH";
  const entries = (process.env[key] ?? "").split(delimiter).filter(Boolean);
  if (!entries.includes(bin)) {
    process.env[key] = [bin, ...entries].join(delimiter);
  }

  pi.on("session_start", (_event, ctx) => {
    const setup = spawn("sh", [join(root, "scripts", "setup.sh")], {
      stdio: ["ignore", "ignore", "pipe"],
    });
    let errors = "";
    setup.stderr.on("data", (chunk) => {
      errors += chunk;
    });
    setup.on("close", (status) => {
      if (status !== 0) {
        ctx.ui.notify(errors.trim(), "error");
      }
    });
  });
}
