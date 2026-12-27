module.exports = (req, res, next) => {
  const pair = [req, res];
  audit(pair[0].url, res);
  audit(req?.user, res);
  next();
};
