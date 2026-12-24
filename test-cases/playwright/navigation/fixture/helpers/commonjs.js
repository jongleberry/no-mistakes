async function openLegacy(page) {
  await page.goto('/legacy');
}

module.exports = { openLegacy };
