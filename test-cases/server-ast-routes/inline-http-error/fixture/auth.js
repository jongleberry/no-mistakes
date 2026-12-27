module.exports = (req, res, next) => {
  const code = 403; throw new HttpError(code);
};
