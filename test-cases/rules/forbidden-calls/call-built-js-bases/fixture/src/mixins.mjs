import { ArrowFactoryOutbox, CrossBoundOutbox, OpenFactoryOutbox } from './bases'

export const makeArrowBase = () => ArrowFactoryOutbox

export function withNsLogging(Base) {
  return class extends Base {
    tag() { return 'ns' }
  }
}

export const ExportedBuilt = withNsLogging(CrossBoundOutbox)

export const makeOpenBase = () => OpenFactoryOutbox

export const aliasedMixin = withNsLogging
