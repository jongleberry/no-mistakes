const router = require("./goods");
module.exports = (req, res, next) => {
  res.end = () => router(req, res, next);
};
