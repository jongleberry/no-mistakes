module.exports = async (req, res, next) => {
  (await pickRouter(res)).handle(req, res, next);
};
