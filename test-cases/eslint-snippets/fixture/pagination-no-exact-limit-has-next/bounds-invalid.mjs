async function identifierBound(pageSize) {
  const rows = await read({ limit: pageSize });
  return { hasNext: rows.length >= pageSize };
}
async function reversedOperands(pageSize) {
  const rows = await read({ limit: pageSize });
  return { hasNext: pageSize <= rows.length };
}
async function pathBound(options) {
  const rows = await read({ limit: options.limit });
  return { hasNext: rows.length === options.limit };
}
async function resultRows(pageLimit) {
  const page = await read({ limit: pageLimit });
  return { hasNext: page.rows.length === pageLimit };
}
async function literalSize() {
  const rows = await read({ limit: 25 });
  return { hasNext: rows.length >= 25 };
}
async function reassignedPathBound(options) {
  const rows = await read({ limit: options.limit + 1 });
  options.limit = 10;
  return { hasNext: rows.length >= options.limit };
}
async function trimmedRows(pageLimit) {
  const page = await read({ limit: pageLimit + 1 });
  page.rows = page.rows.slice(0, pageLimit);
  return { hasNext: page.rows.length === pageLimit };
}
async function literalTrimmedOverfetch() {
  const page = await read({ limit: 26 });
  page.rows = page.rows.slice(0, 25);
  return { hasNext: page.rows.length === 25 };
}
async function literalTrimmedExactFetch() {
  const page = await read({ limit: 25 });
  page.rows = page.rows.slice(0, 25);
  return { hasNext: page.rows.length >= 25 };
}
async function literalCopiedExactFetch() {
  const page = await read({ limit: 25 });
  page.rows = page.rows.slice(0);
  return { hasNext: page.rows.length === 25 };
}
async function literalNegativeStartTrim() {
  const page = await read({ limit: 26 });
  page.rows = page.rows.slice(-25);
  return { hasNext: page.rows.length === 25 };
}
