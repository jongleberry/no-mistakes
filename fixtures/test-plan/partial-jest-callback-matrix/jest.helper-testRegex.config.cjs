const config = { testRegex: ["known/.*[.]test[.]js"] };
function update() { config.testRegex.push("added/.*[.]test[.]js"); }
module.exports = () => {
  update();
  return config;
};
