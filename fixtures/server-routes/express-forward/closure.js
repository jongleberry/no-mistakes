module.exports = (req, res, next) => {
  const make = x => () => require("./goods")(x, res, next);
  make(res)();
  make(req)();
};
