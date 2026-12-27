module.exports = function () {
  const user = arguments[0].user;
  audit(user, arguments[1]);
  arguments[2]();
};
