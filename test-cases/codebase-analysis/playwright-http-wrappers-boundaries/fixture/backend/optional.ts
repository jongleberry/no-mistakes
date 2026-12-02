import Router from "@koa/router";

const router = new Router();

router.get("/api/profiles/:id?", (ctx) => {
  ctx.body = { ok: true };
});
