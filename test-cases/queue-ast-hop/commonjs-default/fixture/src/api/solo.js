const solo = require("../queue-solo");
const tags = require("../set-solo");
exports.send = () => solo.add("send", {});
exports.tag = () => tags.add("quiet");
exports.direct = () => require("../queue-solo").add("direct", {});
exports.quiet = () => require("../set-solo").add("quiet");
