export function unverified(rows: Row[], options: Options, limit: number) {
  const hasNextPage = rows.length === options.pagination.limit;
  const hasMore = rows.length === limit;
  return {
    hasNextPage: rows.length === options.pagination.limit,
    hasMore: rows.length === limit,
  };
}

export function writes(result: Result, rows: Row[], limit: number) {
  result.hasMore = rows.length === limit;
  result.hasNextPage = rows.length === limit;
}

export function assignments(rows: Row[], options: Options, limit: number) {
  let hasNextPage: boolean;
  let hasMore: boolean;
  hasNextPage = rows.length === options.pagination.limit;
  hasMore = rows.length === limit;
  return { hasNextPage, hasMore };
}

export async function verified(limit: number) {
  const rows = await findRows({ limit });
  const hasMore = rows.length === limit;
  return { hasNextPage: rows.length === limit, hasMore };
}
