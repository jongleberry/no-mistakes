module.exports = (req, res, next) => {
  return check(req, res, next);
  function check(req, res, next) {
    next();
  }
};
