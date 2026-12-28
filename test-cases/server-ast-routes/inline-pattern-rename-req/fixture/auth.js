module.exports = function (req, res, next) {
  const { user: alias } = req;
  audit(alias, res);
  next();
};
