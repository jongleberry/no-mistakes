module.exports = (req, res, next) => check(req, res, next);
function check(req, res, next) {
  next();
}
