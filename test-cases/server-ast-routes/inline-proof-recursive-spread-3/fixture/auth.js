const router = require("./goods");
function forward(...args) {
  if (ready) return router(...args);
  forward(null, ...args);
}
module.exports = (req, res, next) => forward(req, res, next);
