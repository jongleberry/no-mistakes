const SCALES = ["small", "large"] as const;
const SOURCES = [{ name: "feed" }] as const;
const suffix = () => "tag";

export const EXPLAIN_SCENARIO_IDS = SOURCES.flatMap((source) =>
  SCALES.map((scale) => `${source.name}-${scale}-${suffix()}`),
);
