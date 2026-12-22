const { env: requiredEnv } = require("node:process");
console.log(requiredEnv.J_SCRIPT_BIND_REQUIRE_ENV);
const { ["env"]: computedEnv } = require("node:process");
console.log(computedEnv.J_SCRIPT_BIND_COMPUTED_ENV);
