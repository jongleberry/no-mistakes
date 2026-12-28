const router = require("./goods");
module.exports = async (req, res, next) => await router(req, res, next);
