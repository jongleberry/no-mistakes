async function extraRow(pageSize) {
  const rows = await read({ limit: pageSize + 1 });
  return { hasNext: rows.length > pageSize };
}
async function extraRowOnPath(options) {
  const rows = await read({ limit: options.limit + 1 });
  return { hasNext: rows.length >= options.limit };
}
async function unrelatedBound(pageSize, other) {
  const rows = await read({ limit: pageSize });
  return { hasNext: rows.length >= other };
}
async function otherPath(options, other) {
  const rows = await read({ limit: options.limit });
  return { hasNext: rows.length === other.limit };
}
async function unrelatedLength(pageSize, items) {
  const rows = await read({ limit: pageSize });
  return { hasNext: items.length >= pageSize, count: rows.length };
}
async function unconfiguredRowProperty(pageLimit) {
  const page = await read({ limit: pageLimit });
  return { hasNext: page.items.length === pageLimit };
}
async function unrelatedField(pageSize) {
  const rows = await read({ limit: pageSize });
  return { isFull: rows.length >= pageSize };
}
async function literalOverfetch() {
  const rows = await read({ limit: 26 });
  return { hasNext: rows.length >= 25 };
}
async function literalWithoutFetchSize() {
  const rows = await read({});
  return { hasNext: rows.length >= 25 };
}
async function localSlice(pageSize, source) {
  const rows = source.slice(0, pageSize);
  return { hasNext: rows.length >= pageSize };
}
async function unknownRowsRewrite(pageLimit) {
  const page = await read({ limit: pageLimit });
  page.rows = dedupe(page.rows);
  return { hasNext: page.rows.length === pageLimit };
}
async function otherFieldWrite(options) {
  const rows = await read({ limit: options.limit + 1 });
  options.offset = 10;
  return { hasNext: rows.length >= options.limit };
}
async function deletedRows(pageLimit) {
  const page = await read({ limit: pageLimit });
  delete page.rows;
  return { hasNext: page.rows.length === pageLimit };
}
async function templateKeyRows(pageLimit) {
  const page = await read({ limit: pageLimit });
  page.rows = dedupe(page.rows);
  return { hasNext: page[`rows`].length === pageLimit };
}
async function literalTrimmedUnrelatedFetch() {
  const page = await read({ limit: 30 });
  page.rows = page.rows.slice(0, 25);
  return { hasNext: page.rows.length === 25 };
}
async function literalTrimmedUnrelatedBound() {
  const page = await read({ limit: 26 });
  page.rows = page.rows.slice(0, 25);
  return { hasNext: page.rows.length === 10 };
}
async function literalTrimmedUnknownRewrite() {
  const page = await read({ limit: 26 });
  page.rows = dedupe(page.rows);
  return { hasNext: page.rows.length === 25 };
}
async function literalUntrimmedOverfetch() {
  const page = await read({ limit: 26 });
  return { hasNext: page.rows.length >= 25 };
}
async function literalDirectSliceStaysSilent() {
  const rows = (await read({ limit: 26 })).slice(0, 25);
  return { hasNext: rows.length >= 25 };
}
async function literalCursorRowRemoved() {
  const page = await read({ limit: 26 });
  page.rows = page.rows.slice(1);
  return { hasNext: page.rows.length === 25 };
}
async function literalCopiedOverfetch() {
  const page = await read({ limit: 26 });
  page.rows = page.rows.slice(0);
  return { hasNext: page.rows.length === 25 };
}
async function literalExtraRowDropped() {
  const page = await read({ limit: 26 });
  page.rows = page.rows.slice(0, -1);
  return { hasNext: page.rows.length === 25 };
}
async function literalLastRowOnly() {
  const page = await read({ limit: 26 });
  page.rows = page.rows.slice(-1);
  return { hasNext: page.rows.length === 25 };
}
