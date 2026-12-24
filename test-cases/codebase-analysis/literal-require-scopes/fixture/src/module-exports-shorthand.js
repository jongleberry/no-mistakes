function checkout(items) {
  return require("./price").total(items);
}

module.exports = { checkout };
