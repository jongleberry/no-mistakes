const e2e = { testMatch: ["**/e2e/**/*.ts"] };
const unit = { testMatch: ["**/*.ts", "!**/e2e/**"] };
module.exports = process.env.E2E ? e2e : unit;
