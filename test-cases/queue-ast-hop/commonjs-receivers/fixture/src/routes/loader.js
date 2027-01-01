import { createRequire } from "node:module";
const require = createRequire(import.meta.url);
const axios = require("axios");
axios.get("/x");
const make = require("axios").create;
make().get("/factory");
const wrapped = _interopRequireDefault(require("axios"));
wrapped.default.get("/wrapped");
function unknown(loader) {
  const require = loader();
  const maybe = require("axios");
  maybe.get("/unknown");
}
function shadow(require) {
  const ordinary = require("axios");
  ordinary.get("quiet");
}
