const config = { testRegex: ["known/.*[.]test[.]js"] };
module.exports = () => {
  config.testRegex.push("added/.*[.]test[.]js");
  return config;
};
