const entries = [];
entries[0] = { basePath: "/docs" };
const pick = ([_, config]) => config;
export default pick([0, ...entries]);
