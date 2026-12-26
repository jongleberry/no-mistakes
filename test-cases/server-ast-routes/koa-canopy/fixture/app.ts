import Router from "@koa/router";

const canopy = new Router({ prefix: "/canopy" });
const grove = new Router({ prefix: "/grove" });
const birds = new Router({ prefix: "/birds" });
birds.all("/:bird", (ctx) => ctx.query.tone);
grove.use("/east", birds.routes(), birds.allowedMethods());
canopy.use(grove.routes(), grove.allowedMethods());
