const router = require("./goods");
module.exports = (req, res, next) =>
  verify(req, function (ok) {
    if (ok) router(req, res, next);
  });
