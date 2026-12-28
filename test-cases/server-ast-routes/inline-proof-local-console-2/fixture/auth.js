const console = require("./barrel");
module.exports = (req, res, next) => console.handle(req, res, next);
