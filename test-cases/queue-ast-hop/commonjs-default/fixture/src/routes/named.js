const { api } = require("../http-named");
const { api: store } = require("../map-named");
api.get("/request");
store.get("quiet");
