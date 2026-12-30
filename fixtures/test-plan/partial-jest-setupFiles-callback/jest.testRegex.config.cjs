module.exports = function () {
const list = ["/known/.*[.]test[.]js$"];
list.push("/added/.*[.]test[.]js$");
return { testRegex: list };
};
