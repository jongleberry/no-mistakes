const { rate } = require("./tax.json");

exports.tax = (cents) => cents * rate;
