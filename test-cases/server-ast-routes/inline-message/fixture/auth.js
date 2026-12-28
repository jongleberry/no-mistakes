module.exports = (req, res, next) => {
  const message = req.url; console.log(message); next();
};
