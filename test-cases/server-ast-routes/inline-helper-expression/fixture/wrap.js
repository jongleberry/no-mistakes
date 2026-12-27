const router = require("./goods");
const forward = function (request, response, next) {
  return router(request, response, next);
};
module.exports = (req, res, next) => forward(req, res, next);
