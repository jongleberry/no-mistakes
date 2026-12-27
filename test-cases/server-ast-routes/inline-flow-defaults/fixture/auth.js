const router = require("./goods");
module.exports = (req, res, next) => {
  function run(a = req, b = res) {
    router(a, b, next);
  }
  run();
};
