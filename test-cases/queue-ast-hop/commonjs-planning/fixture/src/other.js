function unrelated(require) {
  const { mail } = require("./jobs");
  mail.add("send", {});
}
new Set().add("send");
new Map().get("send");

require = loader;
const { mail } = require("./jobs");
mail.add("send", {});
