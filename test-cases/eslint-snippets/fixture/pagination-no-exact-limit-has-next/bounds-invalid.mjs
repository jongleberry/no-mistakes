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
