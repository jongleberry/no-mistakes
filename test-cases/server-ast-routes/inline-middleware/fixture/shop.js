const express = require("express");
const shop = express();
function requireAuth(req, res, next) {
  next();
}
shop.use("/market", requireAuth, require("./goods"), require("./tools"));
shop.use(requireAuth, require("./orders"));
