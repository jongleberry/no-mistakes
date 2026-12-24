module.exports = {
  checkout(items) {
    return require("./price").total(items);
  },
};
