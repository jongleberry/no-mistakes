function forward(req, res, next) {
  next();
}
if (process.env.STORE) forward = require("./goods");
module.exports = (req, res, next) => forward(req, res, next);
