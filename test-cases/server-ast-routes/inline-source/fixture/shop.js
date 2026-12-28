const express = require("express");
const shop = express();
const auth = (req, res, next) => next();
const moduleName = process.env.ROUTER;
shop.use("/market", auth, require(moduleName));
