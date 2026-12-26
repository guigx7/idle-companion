import { spawn } from "node:child_process";
import { readFileSync } from "node:fs";
import { createInterface } from "node:readline";
import { fileURLToPath } from "node:url";
import tailwindcss from "@tailwindcss/vite";
import react from "@vitejs/plugin-react";
import type { Plugin } from "vite";
import { defineConfig } from "vitest/config";

/** `pnpm dev:web`: runs the interface in a browser against the real Rust backend, for UI work. */
function webBackend(): Plugin {
  return {
    name: "web-backend",
    apply: "serve",
    configureServer(server) {
      const binary = fileURLToPath(new URL("../../target/release/examples/stdio", import.meta.url));
      const child = spawn(binary, { stdio: ["pipe", "pipe", "inherit"] });
      const waiting = new Map<number, (line: string) => void>();
      let next = 0;
      createInterface({ input: child.stdout }).on("line", (line) => {
        const { id } = JSON.parse(line) as { id: number };
        waiting.get(id)?.(line);
        waiting.delete(id);
      });
      server.httpServer?.on("close", () => child.kill());
      const ask = (message: object) => new Promise<string>((done) => {
        const id = ++next;
        waiting.set(id, done);
        child.stdin.write(`${JSON.stringify({ ...message, id })}\n`);
      });
      server.middlewares.use("/__picture", (req, res) => {
        const [, game, ...key] = (req.url ?? "").split("/");
        void ask({ game, picture: key.join("/") }).then((line) => {
          const file = (JSON.parse(line) as { ok?: string | null }).ok;
          if (file) res.setHeader("content-type", "image/png").end(readFileSync(file));
          else res.writeHead(404).end();
        });
      });
      server.middlewares.use("/__backend", (req, res) => {
        let body = "";
        req.on("data", (chunk) => (body += chunk));
        req.on("end", () => {
          void ask(JSON.parse(body)).then((line) => res.setHeader("content-type", "application/json").end(line));
        });
      });
    },
  };
}

export default defineConfig(({ mode }) => ({
  plugins: [react(), tailwindcss(), ...(mode === "web" ? [webBackend()] : [])],
  resolve: { alias: { "@": fileURLToPath(new URL("./src", import.meta.url)) } },
  clearScreen: false,
  server: { port: 1420, strictPort: true, host: "localhost", watch: { ignored: ["**/src-tauri/**"] } },
  build: { target: "es2022" },
  test: { environment: "jsdom", setupFiles: ["src/test/setup.ts"] },
}));
