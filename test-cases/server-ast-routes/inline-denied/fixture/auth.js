module.exports = (req, res, next) => {
  if (!req.user) return next(new Error("denied")); next();
};
