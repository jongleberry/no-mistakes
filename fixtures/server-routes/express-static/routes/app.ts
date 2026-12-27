import express, { Router } from "express";
import { API as prefix, DETAIL, STATIC } from "./paths.js";
import { admin, users, createBooks } from "./index";
import direct from "./admin";

const app = express();
const local = Router();
const LOCAL = "/local";
local.get(DETAIL, handler);
local.get(STATIC, handler);
local.get(LOCAL, handler);
app.use(prefix, local);
app.use("/admin", admin);
app.use("/direct", direct);
app.use("/members", users);
function createUsersRouter() {
  const router = Router();
  router.get("/users", handler);
  return router;
}
app.use("/api", createUsersRouter());
app.use("/library", createBooks());
import { UNKNOWN } from "./paths";
import { missing } from "./index";
app.get(UNKNOWN, handler);
app.use("/missing", missing);
const uncertain = Router();
uncertain.get("/hidden", handler);
app.use(UNKNOWN, uncertain);
function choose() {
  const candidate = Router();
  candidate.get("/maybe", handler);
  return flag ? candidate : other;
}
app.use("/unknown", choose());
const createArchive = () => {
  const router = Router();
  router.get(STATIC, handler);
  return router;
};
app.use("/archive", createArchive());
function sometimes() {
  const router = Router();
  router.get("/sometimes", handler);
  if (flag) return router;
}
app.use("/conditional", sometimes());
app.route(UNKNOWN).get(handler);
function pathForRegion() {
  return `/regions/${region}`;
}
const regional = Router();
regional.get("/regions", handler);
app.use(pathForRegion(), regional);
const location = pathForRegion();
app.use(location, regional);
