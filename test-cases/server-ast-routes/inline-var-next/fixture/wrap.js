var forward = (req, res, next) => next();
module.exports = (req, res, next) => forward(req, res, next);
