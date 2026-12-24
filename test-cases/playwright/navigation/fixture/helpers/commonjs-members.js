exports.openArchive = async (page) => {
  await page.goto('/archive');
};
module.exports.openTrash = async (page) => {
  await page.goto('/trash');
};
