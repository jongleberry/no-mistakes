const router = require("./goods");
module.exports = (req, res, next) => router.call(null, req, res, next);
