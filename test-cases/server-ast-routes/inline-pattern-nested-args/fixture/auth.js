module.exports = function (req, res, next) {
  const { 0: { user } } = arguments;
  audit(user, res);
  next();
};
