const express = require("express");
const boats = express.Router();
boats.get("/ferry", list);
module.exports = boats;
