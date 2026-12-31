const load = () => ({ "js$": "babel-jest" });
module.exports = { transform: { ...load(), ".*": "@swc/jest" } };
