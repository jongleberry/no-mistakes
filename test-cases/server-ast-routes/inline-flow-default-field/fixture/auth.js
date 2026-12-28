const router = require("./goods");
module.exports = (req, res, next) => {
  const { request: r = req } = {};
  router(r, res, next);
};
