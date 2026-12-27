function wrap(req, res, next) {
  return require("./goods")(req, res, next);
}
module.exports = wrap;
