const config = { testRegex: ["known/.*[.]test[.]js"] };
function update(value) { value.testRegex.push("added/.*[.]test[.]js"); }
module.exports = () => {
  update(config);
  return config;
};
