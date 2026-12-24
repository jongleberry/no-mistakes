exports.tax = (cents) => cents * require("./tax.json").rate;
