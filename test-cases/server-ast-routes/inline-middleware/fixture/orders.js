const express = require("express");
const orders = express.Router();
orders.get("/orders", (_, res) => res.end());
module.exports = orders;
