const router = require("./goods");
module.exports = function* (req, res, next) {
  yield router(req, res, next);
};
