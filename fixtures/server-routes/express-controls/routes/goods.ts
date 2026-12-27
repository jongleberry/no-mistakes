const express = require("express");
const goods = express.Router();
goods.get("/goods", handler);
module.exports = goods;
