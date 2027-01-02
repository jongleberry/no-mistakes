import express from "express";
const router = express.Router();
router.route("/extra/:id").get(handle);
export default router;
