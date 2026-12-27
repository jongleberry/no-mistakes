const router = require("./goods");
module.exports = (req, res, next) =>
  run(
    class {
      forward() {
        router(req, res, next);
      }
    },
  );
