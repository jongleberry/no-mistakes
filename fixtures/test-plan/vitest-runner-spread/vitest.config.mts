export default {
  test: {
    projects: [
      { test: {
        ...(process.env.CI && { runner: './guard.mts' }),
        ...(process.env.CUSTOM
          ? { environment: './custom.mts' }
          : { snapshotEnvironment: './snapshot.mts' }),
        name: 'owner', include: ['a.test.mts'],
      } },
      { test: {
        ...(process.env.CI && { runner: './guard.mts' }),
        runner: './other.mts', name: 'override', include: ['b.test.mts'],
      } },
    ],
  },
}
