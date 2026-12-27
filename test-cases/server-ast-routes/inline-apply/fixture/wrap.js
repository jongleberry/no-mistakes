const router = require("./goods");
module.exports = (req, res, next) => router.apply(null, [req, res, next]);
