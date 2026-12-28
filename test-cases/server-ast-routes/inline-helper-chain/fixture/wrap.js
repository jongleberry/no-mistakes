const router = require("./goods");
const forward = (...args) => router(...args);
function dispatch(req, res, next) {
  return forward(req, res, next);
}
module.exports = (req, res, next) => dispatch(req, res, next);
