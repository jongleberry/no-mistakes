const router = require("./goods");
module.exports = (req, res, next) => {
  return forward(req, res, next);
  function forward(request, response, done) {
    return new Promise((resolve) => router(request, response, resolve)).then(done);
  }
};
