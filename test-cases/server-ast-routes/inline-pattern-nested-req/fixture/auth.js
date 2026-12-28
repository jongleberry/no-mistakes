module.exports = function (req, res, next) {
  const { profile: { user } } = req;
  audit(user, res);
  next();
};
