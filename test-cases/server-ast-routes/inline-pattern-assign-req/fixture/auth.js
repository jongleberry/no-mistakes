module.exports = function (req, res, next) {
  let user;
  ({ user } = req);
  audit(user, res);
  next();
};
