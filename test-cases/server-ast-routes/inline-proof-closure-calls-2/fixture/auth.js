const router = require("./goods");
function dispatch(r, s) {
  queueMicrotask(() => router(r, s));
}
module.exports = (req, res) => {
  dispatch(req, res);
  dispatch(null, null);
};
