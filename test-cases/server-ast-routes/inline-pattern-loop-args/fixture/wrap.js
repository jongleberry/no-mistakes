const router = require("./goods");
module.exports = function (req, res, next) {
  for (const { 0: user } of [arguments]) {
    router(user, res);
  }
};
