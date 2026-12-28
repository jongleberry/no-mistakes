module.exports = function ({ user }, res, next) {
  audit(user, res);
  next();
};
