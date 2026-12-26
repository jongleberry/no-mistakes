export function page(rows: Row[], options: Options) {
  let hasMore = rows.length == options.pagination.limit;
  hasMore = rows.length === 100;
  hasMore = pageSize() <= rows.length;
  return hasMore;
}
