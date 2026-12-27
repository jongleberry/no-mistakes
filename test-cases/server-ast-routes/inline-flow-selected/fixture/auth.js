module.exports = (req, res, next) => {
  const router = pickRouter(req);
  router.handle(req, res, next);
};
