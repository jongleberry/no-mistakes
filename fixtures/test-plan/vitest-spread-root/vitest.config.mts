export default {
  test: {
    runner: './root.mts',
    projects: [
      { extends: true, root: './pkg', test: {
        ...(process.env.CI && { runner: './ci.mts' }),
        ...(process.env.CI && { runner: '../guard.mts', environment: '../env.mts', snapshotEnvironment: '../snapshot.mts' }),
        ...(process.env.CUSTOM ? { environment: "custom" } : { environment: "jsdom" }),
        ...(process.env.ASSERT && { runner: "../asserted.mts" as const }),
        name: 'parent', include: ['parent.test.mts'],
      } },
    ],
  },
}
