const router = require("./goods");
module.exports = function (req, res, next) {
  return router.apply(this, arguments);
};
