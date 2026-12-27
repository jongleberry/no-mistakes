const router = require("./goods");
const forward = (req, res, next) => router(req, res, next);
module.exports = (req, res, next) => forward(req, res, next);
