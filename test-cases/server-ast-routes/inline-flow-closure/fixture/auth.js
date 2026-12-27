const router = require("./goods");
module.exports = (req, res, next) => {
  function outer(r) {
    function middle(b) {
      const send = () => router(r, b, next);
      send();
    }
    middle(res);
  }
  outer(req);
  outer(null);
};
