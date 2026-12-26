import Koa from "koa";
import Branch from "./branch";

const forest = new Koa();
const grove = new Branch({ prefix: "/grove" });
grove.get("/birds", (ctx) => ctx.query.tone);
forest.use(grove.routes());
forest.use(grove.allowedMethods());
