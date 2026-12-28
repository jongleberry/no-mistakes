module.exports = (req, res, next) => {
  (pickRouter(res) || fallback).handle(req, res, next);
};
