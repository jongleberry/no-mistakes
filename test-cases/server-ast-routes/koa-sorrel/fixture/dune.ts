import Koa from "koa";
import Router from "./router.ts";
const app = new Koa();
const list = () => {};
const dune = new Router({ prefix: "/dune" });
dune.get("/sorrel", list);
app.use(dune.routes());
app.use(dune.allowedMethods());
