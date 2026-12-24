import { readFileSync } from "node:fs";
import { createServer } from "node:http";

const server = createServer((_request, response) => {
  response.end(readFileSync("data/server.json", "utf8"));
});

export { server };
