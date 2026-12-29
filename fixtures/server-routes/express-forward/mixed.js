module.exports = (req, res, next) => {
  const router = flag ? require("./goods") : pickRouter(req);
  router(req, res, next);
};
