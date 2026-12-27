module.exports = (req, res, next) => {
  function check(r, s) { verify(r.url, s.statusCode); } check(req, res); next();
};
