async function page(limit) {
  const rows = await findRows({ limit });
  const hasNext = rows.length === limit;
  const result = { hasMore: limit <= rows.length };
  result.hasMore = rows.length >= limit;
  return { rows, hasNext, result };
}
async function unrelatedOverfetch(limit) {
  const other = await findRows({ limit: limit + 1 });
  const rows = await findRows({ limit });
  return { other, hasNext: rows.length === limit };
}
async function overriddenLimit(limit) {
  const rows = await findRows({ limit: limit + 1, ...defaults });
  return { hasNext: rows.length >= limit };
}
async function changedLimit(limit) {
  const rows = await findRows({ limit: limit + 1 });
  limit += 1;
  return { hasNext: rows.length >= limit };
}
async function initializedAgain() {
  var limit = 10;
  const rows = await findRows({ limit: limit + 1 });
  var limit = 11;
  return { hasNext: rows.length >= limit };
}
async function offsetIsNotLimit(limit) {
  const rows = await query.limit(limit).offset(limit + 1).execute();
  return { hasMore: rows.length >= limit };
}
async function looseEquality(limit) {
  const rows = await findRows({ limit });
  return { hasNext: rows.length == limit, hasMore: limit == rows.length };
}
