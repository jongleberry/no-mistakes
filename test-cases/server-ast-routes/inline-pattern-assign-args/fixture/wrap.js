const router = require("./goods");
module.exports = function (req, res, next) {
  let user;
  ({ 0: user } = arguments);
  router(user, res);
};
