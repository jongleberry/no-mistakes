const router = process.env.STORE ? require("./goods") : require("./other");
module.exports = (req, res, next) => router(req, res, next);
