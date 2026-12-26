// Builds what the shell needs beside itself: the browser extension and the native host.
import { execFileSync } from "node:child_process";
import { copyFileSync, mkdirSync } from "node:fs";
import { fileURLToPath } from "node:url";

const root = fileURLToPath(new URL("../../../", import.meta.url));
const release = process.argv.includes("--release");
const run = (command, args) =>
  execFileSync(command, args, { cwd: root, stdio: "inherit", shell: process.platform === "win32" });

run("pnpm", ["--filter", "@idle-companion/browser-extension", "build"]);
run("cargo", ["build", "-p", "idle-companion-host", ...(release ? ["--release"] : [])]);

if (release) {
  // The bundler expects the target triple in the name.
  const triple = /host: (\S+)/.exec(execFileSync("rustc", ["-vV"], { encoding: "utf8" }))[1];
  const suffix = triple.includes("windows") ? ".exe" : "";
  const folder = `${root}apps/desktop/src-tauri/binaries`;
  mkdirSync(folder, { recursive: true });
  copyFileSync(
    `${root}target/release/idle-companion-host${suffix}`,
    `${folder}/idle-companion-host-${triple}${suffix}`,
  );
}
