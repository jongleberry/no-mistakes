const express = require("express");
const router = express.Router();
router.get("/guarded", handler);
module.exports = router;
