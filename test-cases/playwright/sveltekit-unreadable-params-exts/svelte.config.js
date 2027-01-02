export default {
  extensions: getExtensions(),
  kit: {
    moduleExtensions: getModuleExtensions(),
    files: {
      params: process.env.PARAMS_DIR,
    },
  },
};
