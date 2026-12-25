export function page(rows: Row[], limit: number) {
  const hasNextPage = rows.length === limit;
  return { hasNextPage };
}

export function helperPage(rows: Row[]) {
  return { hasNextPage: rows.length === pageSize() };
}

export async function fetched(limit: number) {
  const rows = await findRows({ limit });
  return { hasMore: rows.length === limit };
}
