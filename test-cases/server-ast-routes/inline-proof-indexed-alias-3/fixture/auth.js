const router = require("./goods");
module.exports = (...args) => {
  const request = args["0"];
  router(request, args[1], args[2]);
};
