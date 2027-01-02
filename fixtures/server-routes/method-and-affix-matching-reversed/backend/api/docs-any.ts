import express from "express";

const router = express.Router();
router.get("/:name", (_req, res) => {
  res.json({ ok: true });
});
export { router as docsAny };
