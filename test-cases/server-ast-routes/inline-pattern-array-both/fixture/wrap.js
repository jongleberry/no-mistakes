const router = require("./goods");
module.exports = function (req, res, next) {
  const [a, b] = [req, res];
  router(a, b);
};
