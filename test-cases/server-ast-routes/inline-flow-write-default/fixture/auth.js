const router = require("./goods");
module.exports = (req, res, next) => {
  let a, b;
  ({ request: a = req, b = res } = {});
  router(a, b, next);
};
