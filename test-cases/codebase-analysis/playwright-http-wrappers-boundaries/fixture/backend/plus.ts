import Router from "@koa/router";

const router = new Router();

router.get("/api/assets/:path+", (ctx) => {
  ctx.body = { ok: true };
});
