const { format } = require("@store/money");

exports.label = (cents) => format(cents);
