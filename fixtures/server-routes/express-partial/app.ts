import express from "express";
import imported from "./imported";

const app = express();
const local = express.Router();
local.get("/local", handler);
app.use(require(process.env.PREFIX_MODULE), local, imported, require("./child"));
app.use("/known", local, imported, require("./child"));

const router = express.Router();
app.use(require("cors")(), router);
router.get(["/direct", "/other"], handler);
const endpoint = router.route(["/users", "/accounts"]);
endpoint.get(handler);
router.route(["/cats", "/dogs"]).get(handler);
const mixed = router.route(["/first", process.env.PATH_A, "/last"]);
mixed.post(handler);
router.route(["/start", process.env.PATH_B, "/end"]).put(handler);
const single = router.route("/single");
single.get(handler);
router.route("/chain").get(handler);
