const router = require("./goods");
module.exports = function wrap(req, res, next) {
  if (req.preview) {
    const router = (request, response) => response.end(request.url);
    return router(req, res);
  }
  return router(req, res, next);
};
