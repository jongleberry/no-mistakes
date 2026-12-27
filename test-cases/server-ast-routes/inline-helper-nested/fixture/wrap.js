const router = require("./goods");
module.exports = (req, res, next) => {
  return forward(req, res, next);
  function forward(request, response, done) {
    return router(request, response, done);
  }
};
