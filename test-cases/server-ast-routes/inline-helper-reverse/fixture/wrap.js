const router = require("./goods");
module.exports = (req, res, next) => {
  function send(s, r) { router(r, s, next); } send(res, req);
};
