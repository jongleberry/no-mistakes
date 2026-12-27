const router = require("./goods");
module.exports = function (req, res, next) {
  const [request, ...tail] = arguments;
  router(request, ...tail);
};
