function loadPrice() {
  return require("./price");
}

exports.total = loadPrice().total;
