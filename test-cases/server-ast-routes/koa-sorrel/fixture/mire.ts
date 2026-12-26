import Koa from "koa";
import Router from "./router.ts";
const app = new Koa();
const list = () => {};
export const mire = new Router({ prefix: "/mire" });
mire.get("/sorrel", list);
app.use(mire.routes());
app.use(mire.allowedMethods());
