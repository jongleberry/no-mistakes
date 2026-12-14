import { configDefaults, defineConfig } from 'vitest/config'
import { reexportedTests } from './barrel-tests.mts'
import { testLists } from './member-tests.mts'
import { exportedReassigned } from './reassigned-tests.mts'
import * as patternNs from './star-barrel.mts'

const localPatternEntry = 'tests/local-spread.test.mts'
const patternLabels: Record<string, string> = {}
patternLabels[localPatternEntry] = 'local'
const localOnlyTests = [, localPatternEntry]
const outerShadowedItems = ['tests/shadowed.test.mts']
const localGroups = { nested: ['tests/local-member.test.mts'] }
const staticSpread = { extra: ['tests/unused.test.mts'], ...localGroups }
const nonStringSpread = [123]
const selfCycle = [...selfCycle]
const selfCycleObj = { nested: [...selfCycleObj.nested] }

let localReassigned = ['tests/data.test.mts']
localReassigned = ['tests/other.test.mts']

let nestedReassigned = ['tests/data.test.mts']
;(nestedReassigned = ['tests/other.test.mts'])[0] = 'tests/other.test.mts'

const tsAssertReassigned = ['tests/data.test.mts']
tsAssertReassigned[0]! = 'tests/other.test.mts'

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
  const _callbackOnly = (outerShadowedItems: unknown) => outerShadowedItems
  const testLists = { grouped: [...outerShadowedItems] }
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
            ...nestedReassigned,
            ...tsAssertReassigned,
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
