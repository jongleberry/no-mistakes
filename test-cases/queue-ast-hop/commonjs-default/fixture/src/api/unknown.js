const unresolved = require("../unknown");
unresolved.add("unknown", {});
require("../unknown").add("inline", {});
const { solo } = require("../unknown-named");
solo.add("named", {});
