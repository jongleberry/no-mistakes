import express from "express";
import child, { createRouter as make, prefix, path } from "./items";
export const app = express();
app.use("/inline", make());
const saved = make();
{
  const make = () => express.Router();
  app.use("/saved", saved);
}
const mounted = app.use("/direct", child);
app.use(prefix, child);
app.get(path, (_, res) => res.end("ok"));
