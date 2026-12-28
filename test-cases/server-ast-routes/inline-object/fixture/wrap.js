const router = require("./goods");
module.exports = (req, res, next) => run({ forward: () => router(req, res, next) });
