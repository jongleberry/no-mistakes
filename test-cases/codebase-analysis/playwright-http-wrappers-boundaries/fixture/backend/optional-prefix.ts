import Router from "@koa/router";

const router = new Router();

router.get("/api/team/:version?/profiles/:id?", (ctx) => {
  ctx.body = { ok: true };
});
