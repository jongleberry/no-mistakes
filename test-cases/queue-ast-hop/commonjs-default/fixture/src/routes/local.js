const api = require("../http-local");
const store = require("../map-local");
api.get("/request");
store.get("quiet");
require("../http-local").get("/direct");
require("../map-local").get("quiet");
