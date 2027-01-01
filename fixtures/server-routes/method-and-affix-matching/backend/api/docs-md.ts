import express from "express";

const router = express.Router();
router.get("/:name.md", (_req, res) => {
  res.send("# doc");
});
router.get("/prefixed/v-:name.md", (_req, res) => {
  res.send("# prefixed");
});
export { router as docsMd };
