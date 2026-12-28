module.exports = function (req, res, next) {
  const { user } = res;
  audit(user, res);
  next();
};
