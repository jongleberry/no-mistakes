const config = {
  kit: {
    paths: {
      base: "",
    },
  },
};
config.kit.paths.base = process.env.BASE_PATH;
export default config;
