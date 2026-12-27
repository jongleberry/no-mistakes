export default {
  test: {
    runner: '@example/guard',
    environment: './custom.mts',
    snapshotEnvironment: './snapshot.mts',
    projects: [
      { extends: true, test: { name: 'owner', include: ['a.test.mts'] } },
      { extends: true, test: {
        name: 'plain', include: ['b.test.mts'], runner: 'vitest/runners',
        environment: 'node', snapshotEnvironment: './other.mts',
      } },
    ],
  },
}
