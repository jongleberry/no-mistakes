import express from "express";
const router = express.Router();
router.route("/extra/:rest*").head(handle);
export default router;
