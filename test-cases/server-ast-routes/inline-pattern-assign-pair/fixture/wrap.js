const router = require("./goods");
module.exports = function (req, res, next) {
  let user;
  ({ user } = { user: req, res });
  router(user, res);
};
