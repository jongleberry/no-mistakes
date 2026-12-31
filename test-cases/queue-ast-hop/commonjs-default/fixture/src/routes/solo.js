const api = require("../http-solo");
const store = require("../map-solo");
api.get("/request");
store.get("quiet");
require("../http-solo").get("/direct");
require("../map-solo").get("quiet");
