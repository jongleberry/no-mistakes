var exclusions = ["**/node_modules/**", "**/.git/**"];

export default {
  test: {
    // no-mistakes-disable-next-line vitest-default-excludes
    exclude: [...exclusions],
  },
};
