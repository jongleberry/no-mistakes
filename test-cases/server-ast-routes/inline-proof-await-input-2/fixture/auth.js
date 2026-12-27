const router = require("./goods");
module.exports = async (req, res, next) => {
  const request = await req;
  router(request, res, next);
};
