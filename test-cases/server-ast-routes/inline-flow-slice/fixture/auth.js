const router = require("./goods");
module.exports = (req, res, next) => {
  router(...[req, res, next].slice());
};
