module.exports = (req, res, next) => {
  const body = { ok: 1 }; if (!req.user) return res.send(body); next();
};
