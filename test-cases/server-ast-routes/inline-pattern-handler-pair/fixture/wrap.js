const router = require("./goods");
module.exports = function (...[user, res, next]) {
  router(user, res);
};
