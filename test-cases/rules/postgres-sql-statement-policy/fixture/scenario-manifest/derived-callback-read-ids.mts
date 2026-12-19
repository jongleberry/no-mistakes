const SOURCES = [
  { name: 'feed', live: true },
  { name: 'archive', live: false },
] as const;
const labels: string[] = [];
SOURCES.forEach((source) => {
  const label = `${source.name}:${source.live}`;
  labels.push(label);
});

export const EXPLAIN_SCENARIO_IDS = SOURCES.map((source) => source.name);
