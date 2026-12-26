import Koa from "koa";
import Router from "./router.ts";
const app = new Koa();
const list = () => {};
const glen = new Router({ prefix: "/glen" });
glen.get("/sorrel", list);
app.use(glen.routes()).use(glen.allowedMethods());
