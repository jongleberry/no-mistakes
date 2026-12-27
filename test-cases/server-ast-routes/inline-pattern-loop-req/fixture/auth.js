module.exports = function (req, res, next) {
  for (const { user } of [req]) {
    audit(user, res);
  }
  next();
};
