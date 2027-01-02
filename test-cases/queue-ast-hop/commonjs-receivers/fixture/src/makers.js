function makeClient() {
  return require("axios").create();
}
function makeStore() {
  return new Map();
}
module.exports = { makeClient, makeStore };
