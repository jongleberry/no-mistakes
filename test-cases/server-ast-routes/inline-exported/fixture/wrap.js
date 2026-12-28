const router = require("./goods");
module.exports = (req, res, next) => {
  exports.forward = () => router(req, res, next);
};
