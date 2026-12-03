async function page(limit) {
  const rows = await findRows({ limit: limit + 1 });
  return { rows: rows.slice(0, limit), hasNext: rows.length > limit };
}
async function fetchedExtra(limit) {
  const rows = await query.limit(1 + limit).execute();
  return { hasMore: rows.length >= limit };
}
async function options(limit) {
  const rows = await findRows({ take: limit + 1 });
  return { hasNext: rows.length >= limit };
}
function unrelated(rows, limit) {
  return { isFull: rows.length === limit };
}
async function legacy(limit) {
  const rows = await findRows({ limit });
  // no-mistakes-disable-next-line pagination-no-exact-limit-has-next -- legacy response
  const hasNext = rows.length === limit;
  return hasNext;
}
async function positional(limit) {
  const rows = await findRows(limit + 1);
  return { hasNext: rows.length >= limit };
}
async function memberFetch(api, limit) {
  const rows = await api.fetch({ limit: limit + 1 });
  return { hasNext: rows.length >= limit };
}
async function normalizedLimit(api, limit) {
  limit = Math.min(limit, 100);
  const rows = await api.fetch(limit + 1);
  return { hasNext: rows.length >= limit };
}
async function offsetAfterLimit(limit, offset) {
  const rows = await query.limit(limit + 1).offset(offset).execute();
  return { hasNext: rows.length >= limit };
}
async function previouslyInitialized() {
  const limit = 10;
  const rows = await findRows({ limit: limit + 1 });
  return { hasNext: rows.length >= limit };
}
function localArray() {
  const rows = ["a", "b"];
  const limit = 2;
  return { hasNext: rows.length === limit };
}
async function localSlice(limit, source) {
  const rows = source.slice(0, limit + 1);
  return { hasMore: rows.length >= limit };
}
