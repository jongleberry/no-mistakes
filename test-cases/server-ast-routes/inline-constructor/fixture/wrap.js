const router = require("./goods");
module.exports = (req, res, next) => new router(req, res, next);
