const router = require("./goods");
module.exports = (req, res, next) => {
  const args = [...headers, req];
  router(args[2], res, next);
};
