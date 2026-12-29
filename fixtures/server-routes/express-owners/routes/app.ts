import express, { Router } from "express";
import createDefault from "./arrow";
import createFunction from "./function";
import { listed, runtime } from "./paths";
import { arrayRouter } from "./array";
import { choose } from "./choose";
import { hidden } from "./hidden";
const app = express();
function createRouter() {
  const router = Router();
  const endpoint = router.route("/users");
  endpoint.get(handler);
  return router;
}
app.use("/api", createRouter());
{
  const makeRouter = () => {
    const router = Router();
    router.get("/a", handler);
    return router;
  };
  app.use("/one", makeRouter());
}
{
  const makeRouter = () => {
    const router = Router();
    router.get("/b", handler);
    return router;
  };
  app.use("/two", makeRouter());
}
app.use("/default", createDefault());
app.use("/function", createFunction());
app.use("/group", [arrayRouter, ...unknown]);
app.get(["/known", listed, runtime], handler);
app.use("/conditional", choose());
app.get(runtime, handler);
app.use(runtime, hidden);
