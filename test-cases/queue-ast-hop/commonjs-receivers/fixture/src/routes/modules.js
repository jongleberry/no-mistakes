import { createRequire } from "node:module";
const require = createRequire(import.meta.url);
const clients = require("../client");
clients.api.get("/held");
clients.store.get("quiet");
const { api } = require("../client");
api.get("/direct");
require("../client").api.get("/inline");
function unknown(loader) {
  const require = loader();
  const maybe = require("../client");
  maybe.api.get("/unknown");
  maybe.store.get("quiet");
}
function shadow(require) {
  require("../client").api.get("quiet");
}
