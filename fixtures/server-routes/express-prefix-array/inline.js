const express = require("express");
const router = express.Router();
router.get("/inline", handler);
module.exports = router;
