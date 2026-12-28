const express = require("express");
module.exports = function createGoods() {
  const goods = express.Router();
  goods.get("/bolts", (_, res) => res.end());
  return goods;
};
