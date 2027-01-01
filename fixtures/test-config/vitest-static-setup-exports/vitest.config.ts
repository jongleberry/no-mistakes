import { cycle, files, named, spread } from './helpers'

export default {
  test: {
    setupFiles: files,
    projects: [
      {
        test: {
          name: 'spread-exported',
          setupFiles: spread,
        },
      },
      {
        // The root also imports inner-setup. Isolate the cyclic export.
        extends: false,
        test: {
          name: 'cycle-exported',
          setupFiles: cycle,
        },
      },
      {
        test: {
          name: 'named-exported',
          setupFiles: named,
        },
      },
    ],
  },
}
