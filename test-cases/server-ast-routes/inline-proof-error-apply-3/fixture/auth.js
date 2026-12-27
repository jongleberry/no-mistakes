const router = require("./goods");
function helper(err, req, res, next) {
  router(req, res, next);
}
module.exports = function (err, req, res, next) {
  helper.apply(this, arguments);
};
