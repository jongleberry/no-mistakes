export default {
  test: {
    runner: '../root-runner.mts', environment: '../root-environment.mts', snapshotEnvironment: '../root-snapshotEnvironment.mts',
    projects: [
      { extends: false, root: './pkg', test: {
        runner: '../early-runner.mts', environment: '../early-environment.mts', snapshotEnvironment: '../early-snapshotEnvironment.mts',
        ...(process.env.CI && { runner: './ci-runner.mts', environment: './ci-environment.mts', snapshotEnvironment: './ci-snapshotEnvironment.mts' }),
        runner: '../last-runner.mts', environment: '../last-environment.mts', snapshotEnvironment: '../last-snapshotEnvironment.mts',
        name: 'local', include: ['local.test.mts'],
      } },
      { extends: true, root: './pkg', test: {
        ...(process.env.CI && { runner: './ci-runner.mts', environment: './ci-environment.mts', snapshotEnvironment: './ci-snapshotEnvironment.mts' }),
        runner: '../last-runner.mts', environment: '../last-environment.mts', snapshotEnvironment: '../last-snapshotEnvironment.mts',
        name: 'parent', include: ['parent.test.mts'],
      } },
      { extends: process.env.INHERIT === "1", root: './pkg', test: {
        ...(process.env.CI && { runner: './ci-runner.mts', environment: './ci-environment.mts', snapshotEnvironment: './ci-snapshotEnvironment.mts' }),
        runner: '../last-runner.mts', environment: '../last-environment.mts', snapshotEnvironment: '../last-snapshotEnvironment.mts',
        name: 'maybe', include: ['maybe.test.mts'],
      } },
    ],
  },
}
