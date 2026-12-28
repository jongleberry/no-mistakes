const router = require("./goods");
module.exports = (req, res, next) => {
  function forward(r) { router(r, res, next); }
  forward(req);
};
