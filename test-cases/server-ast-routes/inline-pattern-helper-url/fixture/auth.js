const log = ({ url }, res) => audit(url, res);
module.exports = (req, res, next) => {
  log(req, res);
  next();
};
