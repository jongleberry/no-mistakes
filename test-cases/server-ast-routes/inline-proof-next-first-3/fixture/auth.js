const router = require("./goods");
module.exports = (req, res, next) => (req.x ? next : router)(req, res, next);
