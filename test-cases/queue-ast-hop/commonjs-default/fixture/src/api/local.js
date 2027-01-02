const solo = require("../queue-local");
const tags = require("../set-local");
exports.send = () => solo.add("send", {});
exports.tag = () => tags.add("quiet");
exports.direct = () => require("../queue-local").add("direct", {});
exports.quiet = () => require("../set-local").add("quiet");
