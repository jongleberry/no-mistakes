module.exports = (req, res, next) => {
  const id = req.params.id; audit`id: ${id}`; next();
};
