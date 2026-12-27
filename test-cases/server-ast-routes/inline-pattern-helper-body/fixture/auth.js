module.exports = function (req, res, next) {
  const log = ({ user }, res) => audit(user, res);
  log(req.body, res);
  next();
};
