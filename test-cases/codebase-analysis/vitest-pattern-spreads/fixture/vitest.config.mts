import { configDefaults, defineConfig } from 'vitest/config'
import { reexportedTests } from './barrel-tests.mts'
import { testLists } from './member-tests.mts'
import * as patternNs from './star-barrel.mts'

const localOnlyTests = [, 'tests/local-spread.test.mts']
const localGroups = { nested: ['tests/local-member.test.mts'] }
const nonStringSpread = [123]
const selfCycle = [...selfCycle]
const selfCycleObj = { nested: [...selfCycleObj.nested] }

export default defineConfig({
  test: {
    projects: [
      {
        extends: true,
        test: {
          name: 'unit-no-data',
          include: [
            ...reexportedTests,
            ...localOnlyTests,
            ...testLists.grouped,
            ...patternNs.starNoDataTests,
            ...localGroups.nested,
          ],
        },
      },
      {
        extends: true,
        test: {
          name: 'unit-single',
          include: 'tests/single.test.mts',
        },
      },
      {
        extends: true,
        test: {
          name: 'unit-data',
          include: ['tests/**/*.test.mts'],
          exclude: [
            ...configDefaults.exclude,
            ...reexportedTests,
            ...localOnlyTests,
            ...testLists.grouped,
            ...patternNs.starNoDataTests,
            ...localGroups.nested,
            'tests/single.test.mts',
            ...unknownSpread,
            ...dynamicList(),
            ...dynamicObj().list,
            ...nonStringSpread,
            ...selfCycle,
            ...selfCycleObj.nested,
            ...testLists.missing,
            ...reexportedTests.missing,
            ...patternNs.missing,
          ],
        },
      },
    ],
  },
})
