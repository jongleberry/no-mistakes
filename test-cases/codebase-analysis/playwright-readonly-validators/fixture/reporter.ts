const browser = { testIdAttribute: "data-old" };
const config = { use: browser, reporter: [["list", { browser }]] };
function* update(reporters) {
  reporters[0][1].browser.testIdAttribute = "data-new";
  yield 0;
}
Array.from(update(config.reporter));
export default config;
