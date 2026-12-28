module.exports = (req, res, next) => {
  console.log(req, res); req.emit("log", req, res); res.send(req, res); next(req, res);
};
