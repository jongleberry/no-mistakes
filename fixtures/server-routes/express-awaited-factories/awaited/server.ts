import express from "express";
const { createRouter: make, prefix, path } = await import("./items");
export const app = express();
app.use("/inline", make());
const saved = make();
{
  const make = () => express.Router();
  app.use("/saved", saved);
}
const { default: child } = await import("./items"),
  mounted = app.use("/direct", child);
app.use(prefix, child);
app.get(path, (_, res) => res.end("ok"));
