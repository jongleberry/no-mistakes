import { configDefaults, defineConfig } from 'vitest/config'
import { reexportedTests } from './barrel-tests.mts'
import { testLists } from './member-tests.mts'
import { exportedReassigned } from './reassigned-tests.mts'
import * as patternNs from './star-barrel.mts'

const localOnlyTests = [, 'tests/local-spread.test.mts']
const localGroups = { nested: ['tests/local-member.test.mts'] }
const staticSpread = { extra: ['tests/unused.test.mts'], ...localGroups }
const nonStringSpread = [123]
const selfCycle = [...selfCycle]
const selfCycleObj = { nested: [...selfCycleObj.nested] }

let localReassigned = ['tests/data.test.mts']
localReassigned = ['tests/other.test.mts']

const mergedLists = Object.assign(
  { exclude: ['tests/data.test.mts'] },
  { exclude: ['tests/other.test.mts'] },
)
const spreadMerged = { exclude: ['tests/data.test.mts'], ...mergedLists }
const computedKey = 'dynamic'
const computedObj = { exclude: ['tests/data.test.mts'], [computedKey]: ['tests/other.test.mts'] }
const methodObj = {
  exclude() {
    return ['tests/data.test.mts']
  },
}

function makeShadowedProject() {
  const testLists = { grouped: ['tests/shadowed.test.mts'] }
  return {
    extends: true,
    test: {
      name: 'unit-shadowed',
      include: [...testLists.grouped],
    },
  }
}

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
            ...staticSpread.nested,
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
      makeShadowedProject(),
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
            ...staticSpread.nested,
            'tests/single.test.mts',
            'tests/shadowed.test.mts',
            ...unknownSpread,
            ...dynamicList(),
            ...dynamicObj().list,
            ...nonStringSpread,
            ...selfCycle,
            ...selfCycleObj.nested,
            ...localReassigned,
            ...exportedReassigned,
            ...mergedLists.exclude,
            ...spreadMerged.exclude,
            ...computedObj.exclude,
            ...methodObj.exclude,
            ...testLists.missing,
            ...reexportedTests.missing,
            ...patternNs.missing,
          ],
        },
      },
    ],
  },
})
