// Static dev server with no-store caching (module dev velocity).
import { createServer } from "node:http";
import { readFile, stat } from "node:fs/promises";
import { extname, join, normalize, resolve } from "node:path";

const root = resolve(process.argv[process.argv.length - 2] ?? ".");
const port = Number(process.argv[process.argv.length - 1] ?? 8734) || 8734;

const MIME = {
  ".html": "text/html; charset=utf-8",
  ".js": "text/javascript; charset=utf-8",
  ".css": "text/css; charset=utf-8",
  ".json": "application/json",
  ".webp": "image/webp",
  ".png": "image/png",
  ".ico": "image/x-icon",
  ".svg": "image/svg+xml",
  ".wasm": "application/wasm",
};

createServer(async (req, res) => {
  const url = (req.url ?? "/").split("?")[0];
  let path = normalize(join(root, url.slice(1)));
  if (!path.startsWith(normalize(root))) { res.writeHead(403); res.end(); return; }
  try {
    const st = await stat(path);
    if (st.isDirectory()) path = join(path, "index.html");
    const body = await readFile(path);
    res.writeHead(200, {
      "Content-Type": MIME[extname(path)] ?? "application/octet-stream",
      "Content-Length": String(body.length),
      "Cache-Control": "no-store",
    });
    res.end(body);
  } catch {
    res.writeHead(404); res.end("not found");
  }
}).listen(port, "127.0.0.1", () => console.log(`serving ${root} on :${port}`));