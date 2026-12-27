module.exports = function wrap(req, res, next) {
  const router = require("./goods");
  return router(req, res, next);
};
