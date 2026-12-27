const router = require("./goods");
module.exports = (req, res, next) => {
  const ctx = { req };
  const { req: r } = ctx;
  router(r, res, next);
};
