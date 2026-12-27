const router = require("./goods");
module.exports = (err, req, res, next) => {
  router(req, res, next);
};
