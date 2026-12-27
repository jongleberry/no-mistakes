const router = require("./goods");
function forward(req, res, next) {
  if (req.retry) return forward(req, res, next);
  return router(req, res, next);
}
module.exports = (req, res, next) => forward(req, res, next);
