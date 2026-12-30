const config = { testRegex: ["known/.*[.]test[.]js"] };
module.exports = () => {
  const alias = config;
  alias.testRegex.push("added/.*[.]test[.]js");
  return config;
};
