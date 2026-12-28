const express = require("express");
const router = express.Router();
router.get("/named", handler);
module.exports = router;
