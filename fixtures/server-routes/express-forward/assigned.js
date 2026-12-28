module.exports = (req, res, next) => {
  let request;
  [request] = [req];
  require("./goods")(request, res, next);
};
