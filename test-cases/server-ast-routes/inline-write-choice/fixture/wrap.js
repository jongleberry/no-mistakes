const router = require("./goods");
function forward(req, res, next) {
  router(req, res, next);
}
if (process.env.STORE) forward = require("./other");
module.exports = (req, res, next) => forward(req, res, next);
