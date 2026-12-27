import createGoods from "./goods";
module.exports = (req, res, next) => createGoods()(req, res, next);
