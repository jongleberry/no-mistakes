module.exports = function (req, res, next) {
  const { user = null } = req;
  audit(user, res);
  next();
};
