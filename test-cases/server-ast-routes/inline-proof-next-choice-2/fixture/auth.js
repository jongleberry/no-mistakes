const router = require("./goods");
module.exports = (req, res, next) => (req.x ? router : next)(req, res, next);
