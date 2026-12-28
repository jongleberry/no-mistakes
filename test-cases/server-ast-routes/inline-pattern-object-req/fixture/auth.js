module.exports = (req, res, next) => {
  const { user } = req;
  audit(user, res);
  next();
};
