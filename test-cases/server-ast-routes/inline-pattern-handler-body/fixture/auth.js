module.exports = function ({ body: { user } }, res, next) {
  audit(user, res);
  next();
};
