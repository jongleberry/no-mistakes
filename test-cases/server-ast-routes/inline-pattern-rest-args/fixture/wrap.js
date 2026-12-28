const router = require("./goods");
module.exports = function (req, res, next) {
  const { ...user } = arguments;
  router(user, res);
};
