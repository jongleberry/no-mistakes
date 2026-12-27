module.exports = (req, res, next) => {
  console.log(req.url);
  verify(req).then(() => next());
};
