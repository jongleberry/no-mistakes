const answer = (req, res) => res.end(req.url);
module.exports = (req, res) => {
  if (req.cached) return answer(req, res);
  res.status(200);
  return answer(req, res);
};
