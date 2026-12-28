module.exports = (req, res, next) => {
  const user = decode(req.headers.token);
  audit(user, res);
  next();
};
