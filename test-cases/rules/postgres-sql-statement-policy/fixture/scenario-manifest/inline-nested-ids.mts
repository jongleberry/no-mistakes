const SOURCES = ["feed", "archive"] as const;

export const EXPLAIN_SCENARIO_IDS = SOURCES.flatMap((source) =>
  (["small", "large"] as const).map((scale) => `${source}-${scale}`),
);
