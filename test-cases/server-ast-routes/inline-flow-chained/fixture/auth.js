module.exports = (req, res, next) => {
  require("./goods")(req).handle(req, res, next);
};
