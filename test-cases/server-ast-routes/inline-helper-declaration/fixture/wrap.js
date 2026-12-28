const router = require("./goods");
module.exports = (req, res, next) => forward(req, res, next);
function forward(req, res, next) {
  return router(req, res, next);
}
