// no-mistakes-disable-file lint-rule-enforcement
var exclusions = ["**/node_modules/**", "**/.git/**"];

export default {
  test: {
    exclude: [...exclusions],
  },
};
