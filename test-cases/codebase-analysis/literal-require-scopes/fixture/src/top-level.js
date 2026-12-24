const { total } = require("./price");

exports.checkout = (items) => ({ total: total(items) });
