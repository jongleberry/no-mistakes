const SOURCES = [
  { name: 'feed', live: true },
  { name: 'archive', live: false },
] as const;
const published = SOURCES.filter((source) => source.live);
published[0]!.name = 'renamed-feed';

export const EXPLAIN_SCENARIO_IDS = SOURCES.map((source) => source.name);
