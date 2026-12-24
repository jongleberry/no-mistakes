exports.checkout = (items, send) => {
  try {
    return send(items);
  } finally {
    require("./price").total(items);
  }
};
