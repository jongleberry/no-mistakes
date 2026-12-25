function legacyTotal(items) {
  return require("./price").total(items);
}

exports.checkout = (items) => ({ count: items.length });
