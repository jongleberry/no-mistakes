const router = require("./goods");
module.exports = (req, res, next) => new Promise((resolve) => router(req, res, resolve)).then(next);
