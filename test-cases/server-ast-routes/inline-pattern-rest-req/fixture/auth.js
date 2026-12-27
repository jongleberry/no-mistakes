module.exports = function (req, res, next) {
  const { ...user } = req;
  audit(user, res);
  next();
};
