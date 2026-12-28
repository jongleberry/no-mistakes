const router = require("./goods");
module.exports = (req, res, next) => {
  function forward() {
    router(req, res, next);
  }
  forward();
};
