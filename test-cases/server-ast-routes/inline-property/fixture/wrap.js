const router = require("./goods").router;
module.exports = (req, res, next) => router(req, res, next);
