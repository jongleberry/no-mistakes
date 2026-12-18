const SCALES = ["small", "large"] as const;
const SOURCES = [
  { name: "feed", pages: 2, published: true, live: true },
  { name: "archive", pages: 3, published: true, live: false },
  { name: "draft", pages: 1, published: false, live: false },
] as const;

export const EXPLAIN_SCENARIO_IDS = SOURCES.filter((source) => source.published).flatMap((source) =>
  SCALES.map((scale) => `${source.name}-${scale}${source.live ? "" : "-offline"}`),
);
