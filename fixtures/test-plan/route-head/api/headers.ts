import express from "express";
const router = express.Router();
router.route("/extra/:id.md").head(handle);
export default router;
