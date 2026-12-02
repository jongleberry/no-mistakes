import Router from "@koa/router";

const router = new Router();

router.get("/api/archives/:path*", (ctx) => {
  ctx.body = { ok: true };
});
