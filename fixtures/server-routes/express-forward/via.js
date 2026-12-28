module.exports = (req, res, next) => {
  const ctx = {};
  ctx.req = req;
  require("./goods")(ctx.req, res, next);
};
