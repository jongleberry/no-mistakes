const router = require("./goods");
module.exports = (req, res, next) => {
  req = Object.assign(req, { checked: true });
  router(req, res, next);
};
