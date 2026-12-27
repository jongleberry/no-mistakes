const router = require("./goods");
module.exports = (req, res, next) => verify(req).then(() => router(req, res, next));
