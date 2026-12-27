const router = require("./goods");
module.exports = (req, res, next) =>
  run({
    get result() {
      return router(req, res, next);
    },
  });
