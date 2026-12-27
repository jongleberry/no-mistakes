function forward(req, res, next) {
  next();
}
forward = require("./goods");
module.exports = (req, res, next) => forward(req, res, next);
