module.exports = {
  render(invoice) {
    return require("./internal/pdf").render(invoice);
  },
};
