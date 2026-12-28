const router = require("./goods");
module.exports = (req, res, next) => {
  const ctx = flag ? { req, res } : fallback;
  router(ctx.req, ctx.res, next);
};
