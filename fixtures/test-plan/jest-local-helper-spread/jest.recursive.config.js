const a = () => ({ ...a() });
module.exports = { ...a({ testMatch: ["**/none/*.js"] }) };
