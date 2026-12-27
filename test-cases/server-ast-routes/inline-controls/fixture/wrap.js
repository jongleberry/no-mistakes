const router = require("./goods");
module.exports = (req, res, next) => {
  console.log(req.url);
  if (!authorized(req.user)) return res.status(403).json({ errors: ["denied"] });
  next();
};
