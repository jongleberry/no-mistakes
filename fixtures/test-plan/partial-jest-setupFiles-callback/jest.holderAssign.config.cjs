const config = { testRegex: ["/known/.*[.]test[.]js$"] };
module.exports = () => {
  config.testRegex = ["/(added|known)/.*[.]test[.]js$"];
  return { ...config };
};
