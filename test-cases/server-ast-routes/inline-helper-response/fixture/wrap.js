const router = require("./goods");
module.exports = (req, res, next) => {
  function send(s) { router(req, s, next); } send(res);
};
