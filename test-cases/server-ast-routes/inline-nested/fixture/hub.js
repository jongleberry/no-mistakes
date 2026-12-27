const express = require("express");
const hub = express.Router();
hub.use("/water", require("./boats"));
module.exports = hub;
