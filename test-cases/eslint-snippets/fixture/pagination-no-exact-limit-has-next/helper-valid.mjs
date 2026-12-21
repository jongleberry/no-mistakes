export function controls(rows, options, limit) {
  return [
    { hasMore: rows.length === 0 },
    { hasMore: rows.length === limit + 1 },
    { hasMore: rows.length === unrelated(options) },
    { hasMore: rows.length === other.getEffectiveLimit(options) },
    { hasMore: rows.length > getEffectiveLimit(options) },
    { hasMore: rows.length === getEffectiveLimit(options) + 1 },
    { fullBatch: rows.length === 100 },
  ];
}

export async function visible(options) {
  const rows = await read({ limit: 101 });
  return {
    hasMore: rows.length === 100,
    hasNextPage: rows.length === getEffectiveLimit(options),
  };
}
