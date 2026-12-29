import express from "express";
const router = express.Router();
router.get("/items", (_, res) => res.end("ok"));
export default router;
