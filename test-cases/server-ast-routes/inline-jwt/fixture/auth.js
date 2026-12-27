module.exports = (req, res, next) => {
  const token = req.headers.token; req.user = jwt.verify(token, process.env.KEY); next();
};
