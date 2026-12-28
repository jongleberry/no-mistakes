const router = require("./goods");
module.exports = function (req, res, next) {
  for (const { user } of [{ user: req, res }]) {
    router(user, res);
  }
};
