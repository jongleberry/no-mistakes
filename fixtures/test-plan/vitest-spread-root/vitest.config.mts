export default {
  test: {
    runner: './root.mts',
    projects: [
      { extends: true, root: './pkg', test: {
        ...(process.env.CI && { runner: './ci.mts' }),
        ...(process.env.CI && { runner: '../guard.mts', environment: '../env.mts', snapshotEnvironment: '../snapshot.mts' }),
        name: 'parent', include: ['parent.test.mts'],
      } },
    ],
  },
}
