module.exports = (req, res, next) => {
  const ctx = { req, res, name: req.user };
  audit(ctx.name, res);
  console.log(ctx.req.url, res);
  next();
};
