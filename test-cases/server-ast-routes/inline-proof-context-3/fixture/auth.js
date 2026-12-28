const router = require("./goods");
module.exports = (req, res, next) => {
  const ctx = { req, res };
  router(ctx.req, ctx.res, next);
};
