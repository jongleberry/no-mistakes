async function largerCapAfterExactFetch() {
  const page = await read({ limit: 25 });
  page.rows = page.rows.slice(0, 30);
  return { hasNext: page.rows.length === 25 };
}
async function foreignSliceCopy(replacement) {
  const page = await read({ limit: 25 });
  page.rows = replacement.slice(0);
  return { hasNext: page.rows.length === 25 };
}
async function foreignSliceTrim(replacement) {
  const page = await read({ limit: 25 });
  page.rows = replacement.slice(-25);
  return { hasNext: page.rows.length === 25 };
}
async function foreignSliceRange(replacement) {
  const page = await read({ limit: 25 });
  page.rows = replacement.slice(0, 25);
  return { hasNext: page.rows.length === 25 };
}
async function smallerCapAfterExactFetch() {
  const page = await read({ limit: 25 });
  page.rows = page.rows.slice(0, 10);
  return { hasNext: page.rows.length === 25 };
}
async function sameSourceTrim() {
  const page = await read({ limit: 25 });
  page.rows = page.rows.slice(0, 25);
  return { hasNext: page.rows.length === 25 };
}
