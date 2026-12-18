const SCALES = ["small", "large"] as const;
const SOURCES = [{ name: "feed", pages: 2, published: true, live: true }] as const;
SOURCES[0].name = "archive";

export const EXPLAIN_SCENARIO_IDS = SOURCES.flatMap((source) =>
  SCALES.map((scale) => `${source.name}-${scale}`),
);
