const SOURCES = [
  { name: 'feed', live: true, tags: [{ label: 'one' }] },
  { name: 'archive', live: false, tags: [{ label: 'two' }] },
] as const;
SOURCES.forEach((source) => {
  source.name = 'renamed';
});
SOURCES.forEach((source, index, rows) => {
  rows[0].name = 'rewritten';
});
SOURCES.reduce((acc: { name?: string }, source) => {
  acc.name = 'rewritten';
  return source;
}, {});
SOURCES[0].tags.forEach((tag) => {
  tag.label = 'renamed';
});

export const EXPLAIN_SCENARIO_IDS = SOURCES.map((source) => source.name);
