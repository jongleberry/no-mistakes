const router = require("./goods");
module.exports = (req, res, next) => {
  const context = { req, res }; router(context);
};
