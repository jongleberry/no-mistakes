const router = require("./goods");
module.exports = (req, res, next) => {
  let ctx;
  ctx = { req, res };
  router(ctx.req, ctx.res, next);
};
