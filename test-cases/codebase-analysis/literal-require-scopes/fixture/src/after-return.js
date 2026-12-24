exports.checkout = (items) => {
  return total();

  function total() {
    return require("./price").total(items);
  }
};
