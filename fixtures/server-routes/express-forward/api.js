const express = require("express");
const api = express.Router();
api.use("/v1", require("./goods"));
module.exports = api;
