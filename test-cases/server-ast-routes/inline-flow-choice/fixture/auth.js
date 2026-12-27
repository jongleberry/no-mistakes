module.exports = (req, res, next) => {
  (flag ? req : pickRouter(req)).handle(req, res, next);
};
