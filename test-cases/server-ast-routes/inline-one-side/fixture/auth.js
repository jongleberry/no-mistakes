module.exports = (req, res, next) => {
  verify(req); inspect(res); next();
};
