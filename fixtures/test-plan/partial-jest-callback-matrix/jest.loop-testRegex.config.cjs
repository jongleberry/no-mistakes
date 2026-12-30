const config = { testRegex: ["known/.*[.]test[.]js"] };
module.exports = () => {
  for (const value of [config]) { value.testRegex.push("added/.*[.]test[.]js"); }
  return config;
};
