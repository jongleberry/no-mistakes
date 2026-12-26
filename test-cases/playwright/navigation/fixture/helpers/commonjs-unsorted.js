exports.openZebra = async (page) => {
  await page.goto('/zebra');
};
module.exports.openAlpha = async (page) => {
  await page.goto('/alpha');
};
