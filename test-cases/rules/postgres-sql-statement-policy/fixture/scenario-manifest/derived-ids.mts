const ALL_SCALES = ["small", "large", "\u{d83d}\u{de00}"] as const;
const SCALES = ALL_SCALES.filter((scale) => scale !== "\u{d83d}\u{de00}");
const SOURCES = [
  { name: "feed", pages: 2, published: true, live: true },
  { name: "archive", pages: 3, published: true, live: false },
  { name: "draft", pages: 1, published: false, live: false },
] as const;

export const EXPLAIN_SCENARIO_IDS = SOURCES.filter((source) => source.published).flatMap((source) =>
  SCALES.map((scale) => `${source.name}-${scale}${source.live ? "" : "-offline"}`),
);
