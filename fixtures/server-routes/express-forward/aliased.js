module.exports = (req, res, next) => {
  const request = Object.assign(req, {});
  require("./goods")(request, res, next);
};
