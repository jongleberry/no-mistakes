await fern.isVisible().catch(function* () {
  yield "dusk";
  return false;
});
await fern.isHidden().catch(async function* () {
  yield "dawn";
  return true;
});
