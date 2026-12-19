const SOURCES = [
  { name: 'feed', live: true },
  { name: 'archive', live: false },
] as const;
SOURCES.forEach((source) => {
  source.name = 'renamed';
});

export const EXPLAIN_SCENARIO_IDS = SOURCES.map((source) => source.name);
