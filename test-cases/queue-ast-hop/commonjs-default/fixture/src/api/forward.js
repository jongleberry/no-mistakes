const solo = require("../forward");
const tags = require("../forward-set");
exports.forward = () => solo.add("forward", {});
exports.quiet = () => tags.add("quiet", {});
