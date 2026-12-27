const router = require("./goods");
module.exports = (req, res, next) => {
  const forward = () => router(req, res, next);
  verify(req, forward);
};
