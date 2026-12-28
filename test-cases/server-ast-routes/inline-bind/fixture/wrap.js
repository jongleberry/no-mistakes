const router = require("./goods");
module.exports = (req, res, next) => router.bind(null, req, res, next)();
