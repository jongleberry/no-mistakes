import Koa from "koa";
import Router from "@koa/router";
import Filter, { audit, configure } from "./filters";

const app = new Koa();
const birds = new Router({ prefix: "/birds" });
const north = new Filter({ prefix: "/north" });
const south = new Filter({ prefix: "/south" });
const filters = { north, south };

app.proxy = true;
configure(app);
app.use(audit);
app.use(audit());
app.use(filters.north.inspect());
app.use(south.inspect());
app.use(north.routes());
app.use(south.allowedMethods());
birds.get("/", (ctx) => ctx.query.tone);
app.use(birds.routes());
app.use(birds.allowedMethods());
