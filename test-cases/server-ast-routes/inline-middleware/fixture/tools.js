const express = require("express");
const tools = express.Router();
tools.get("/drills", (_, res) => res.end());
module.exports = tools;
