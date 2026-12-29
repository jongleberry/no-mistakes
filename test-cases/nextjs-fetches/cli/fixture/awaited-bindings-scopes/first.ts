import express from "express";
export const router = express.Router();
router.get("/first", (_, res) => res.end("ok"));
