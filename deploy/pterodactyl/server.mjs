import http from "node:http";
import fs from "node:fs";
import path from "node:path";
import { spawn } from "node:child_process";
import { fileURLToPath } from "node:url";

const root = path.dirname(fileURLToPath(import.meta.url));
const webRoot = "/opt/twilight-store/web";
const distRoot = path.join(webRoot, "dist");
const apiPort = Number.parseInt(process.env.API_PORT || "8081", 10);
const publicPort = Number.parseInt(process.env.SERVER_PORT || process.env.PORT || "8080", 10);
const host = "0.0.0.0";
const databaseUrl = process.env.DATABASE_URL || "sqlite:///home/container/twilight-store.db";
const api = spawn("/usr/local/bin/twilight-store-api", [], {
  env: {
    ...process.env,
    PORT: String(apiPort),
    DATABASE_URL: databaseUrl,
    PUBLIC_STORE_URL: process.env.PUBLIC_STORE_URL || "http://localhost:" + publicPort,
  },
  stdio: "inherit",
});

let shuttingDown = false;
api.on("error", (error) => {
  console.error("[Twilight Store] API process failed to start:", error);
  process.exit(1);
});
api.on("exit", (code, signal) => {
  if (!shuttingDown) {
    console.error(`[Twilight Store] API exited unexpectedly (code=${code}, signal=${signal}).`);
    process.exit(code ?? 1);
  }
});

const mimeTypes = {
  ".html": "text/html; charset=utf-8",
  ".js": "text/javascript; charset=utf-8",
  ".mjs": "text/javascript; charset=utf-8",
  ".css": "text/css; charset=utf-8",
  ".json": "application/json; charset=utf-8",
  ".svg": "image/svg+xml",
  ".png": "image/png",
  ".jpg": "image/jpeg",
  ".jpeg": "image/jpeg",
  ".webp": "image/webp",
  ".ico": "image/x-icon",
  ".woff": "font/woff",
  ".woff2": "font/woff2",
  ".txt": "text/plain; charset=utf-8",
};

function proxyApi(req, res) {
  const upstream = http.request({
    hostname: "127.0.0.1",
    port: apiPort,
    path: req.url,
    method: req.method,
    headers: { ...req.headers, host: `127.0.0.1:${apiPort}` },
  }, (response) => {
    res.writeHead(response.statusCode || 502, response.headers);
    response.pipe(res);
  });
  upstream.on("error", (error) => {
    console.error("[Twilight Store] API proxy error:", error.message);
    if (!res.headersSent) res.writeHead(502, { "content-type": "application/json" });
    res.end(JSON.stringify({ error: "Store API is temporarily unavailable" }));
  });
  req.pipe(upstream);
}

const server = http.createServer((req, res) => {
  if (req.url.startsWith("/api/") || req.url === "/health") {
    proxyApi(req, res);
    return;
  }

  let pathname;
  try {
    pathname = decodeURIComponent(new URL(req.url, "http://localhost").pathname);
  } catch {
    res.writeHead(400).end("Bad request");
    return;
  }

  const relative = pathname.replace(/^\\/+/, "");
  let requested = path.resolve(distRoot, relative || "index.html");
  if (requested !== distRoot && !requested.startsWith(distRoot + path.sep)) {
    res.writeHead(403).end("Forbidden");
    return;
  }

  if (!fs.existsSync(requested) || !fs.statSync(requested).isFile()) {
    requested = path.join(distRoot, "index.html");
  }

  const ext = path.extname(requested).toLowerCase();
  res.writeHead(200, {
    "content-type": mimeTypes[ext] || "application/octet-stream",
    "x-content-type-options": "nosniff",
    "referrer-policy": "strict-origin-when-cross-origin",
    "cache-control": ext === ".html" ? "no-cache" : "public, max-age=31536000, immutable",
  });
  fs.createReadStream(requested).pipe(res);
});

server.listen(publicPort, host, () => {
  console.log(`[Twilight Store] Storefront listening on ${host}:${publicPort}`);
  console.log(`[Twilight Store] API proxy target: 127.0.0.1:${apiPort}`);
  console.log(`[Twilight Store] SQLite database: ${databaseUrl}`);
});

function shutdown(signal) {
  if (shuttingDown) return;
  shuttingDown = true;
  console.log(`[Twilight Store] Received ${signal}; shutting down.`);
  server.close(() => {
    api.kill("SIGTERM");
    setTimeout(() => api.kill("SIGKILL"), 8000).unref();
  });
  setTimeout(() => {
    api.kill("SIGTERM");
    process.exit(0);
  }, 9000).unref();
}

process.on("SIGTERM", () => shutdown("SIGTERM"));
process.on("SIGINT", () => shutdown("SIGINT"));
