const router = require("./goods");
module.exports = (req, res, next) => {
  let r;
  ({ req: r } = { req });
  router(r, res, next);
};
