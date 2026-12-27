const router = require("./goods");
module.exports = (req, res, next, run = () => router(req, res, next)) => run();
