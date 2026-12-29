import express from "express";
export const router = express.Router();
router.get("/second", (_, res) => res.end("ok"));
