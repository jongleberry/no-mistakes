const router = require("./goods");
module.exports = (req, res, next) => {
  const args = [...headers, req, res];
  router(args[2], args[3], next);
};
