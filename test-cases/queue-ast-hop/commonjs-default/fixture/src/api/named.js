const { solo } = require("../queue-named");
const { solo: tags } = require("../set-named");
exports.send = () => solo.add("send", {});
exports.tag = () => tags.add("quiet");
