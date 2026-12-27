const router = require("./goods");
module.exports = function (req, res, next) {
  const { user } = { user: req, res };
  router(user, res);
};
