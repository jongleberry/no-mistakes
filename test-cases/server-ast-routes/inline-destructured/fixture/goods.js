const express = require("express");
const goods = express.Router();
goods.get("/bolts", (_, res) => res.end());
module.exports = { router: goods };
