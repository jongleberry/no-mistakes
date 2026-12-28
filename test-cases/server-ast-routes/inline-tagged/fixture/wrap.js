const router = require("./goods");
module.exports = (req, res, next) => tag`${() => router(req, res, next)}`;
