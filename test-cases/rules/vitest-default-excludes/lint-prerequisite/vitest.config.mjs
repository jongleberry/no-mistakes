var exclusions = ["**/node_modules/**", "**/.git/**"];

export default {
  test: {
    exclude: [...exclusions],
  },
};
