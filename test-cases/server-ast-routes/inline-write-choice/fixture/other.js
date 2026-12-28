const express = require("express");
const other = express.Router();
other.get("/tools", (_, res) => res.end());
module.exports = other;
