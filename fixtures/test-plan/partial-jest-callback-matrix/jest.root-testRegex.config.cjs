const config = { rootDir: "known", testRegex: ["known/.*[.]test[.]js"] };
module.exports = () => {
  config.rootDir = ".";
  return config;
};
