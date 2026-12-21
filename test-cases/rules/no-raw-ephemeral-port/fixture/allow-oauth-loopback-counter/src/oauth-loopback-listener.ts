import { createServer } from "node:http";

export function startLoopbackRedirectListener() {
  const server = createServer();
  server.listen(0, "127.0.0.1");
  return server;
}
