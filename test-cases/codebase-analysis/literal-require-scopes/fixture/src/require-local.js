const registry = { "./price": { total: (items) => items.length } };
const require = (name) => registry[name];

exports.checkout = (items) => require("./price").total(items);
