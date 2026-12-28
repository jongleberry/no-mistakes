module.exports = function (req, { user }, next) {
  const res = arguments[1];
  audit(user, res);
  next();
};
