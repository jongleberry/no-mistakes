const router = require("./goods");
module.exports = (req, res, next) => {
  const request = normalize(req);
  router(request, res, next);
};
