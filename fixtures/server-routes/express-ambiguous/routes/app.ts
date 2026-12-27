import express, { Router } from "express";
import { prefix } from "external-config";
import createDefault from "./factory";
const app = express();
const configRouter = Router();
configRouter.get("/config", handler);
app.use(config.apiPrefix, configRouter);
const computed = Router();
computed.get("/computed", handler);
app.use(getPrefix(), computed);
const env = Router();
env.get("/env", handler);
const p = process.env.PREFIX.trim();
app.use(p, env);
const external = Router();
external.get("/external", handler);
app.use(prefix, external);

const existing = Router();
existing.get("/existing", handler);
const makeRouter = () => existing;
app.use("/api", makeRouter());
app.use("/api", createDefault());
function createRouter() {
  const router = Router();
  router.get("/saved", handler);
  return router;
}
const saved = createRouter();
app.use("/api", saved);
