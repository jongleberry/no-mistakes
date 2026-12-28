const express = require("express");
const router = express.Router();
router.get("/nested", handler);
module.exports = router;
