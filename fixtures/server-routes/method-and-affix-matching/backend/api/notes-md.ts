import express from "express";

const app = express();
app.get("/api/notes/:name.md", (_req, res) => {
  res.send("# note");
});
export { app as notesMd };
