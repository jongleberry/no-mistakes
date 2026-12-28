const router = require("./goods");
module.exports = function (...{ 0: user, 1: res, 2: next }) {
  router(user, res);
};
