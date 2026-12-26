await fern.isVisible().catch(function () {
  record("dusk");
  return false;
});
await fern.isHidden().catch(async function () {
  record("dawn");
  return true;
});
