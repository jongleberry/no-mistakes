module.exports = (req, res, next) => {
  load(req.params.id).then(() => next()).catch(next);
};
