const express = require("express");
const router = express.Router();
router.get("/bolts", (_, res) => res.end());
module.exports = (req, res, next) => router(req, res, next);
