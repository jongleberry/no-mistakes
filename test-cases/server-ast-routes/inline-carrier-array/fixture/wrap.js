const router = require("./goods");
module.exports = (req, res, next) => {
  const pair = [req, res]; router(pair);
};
