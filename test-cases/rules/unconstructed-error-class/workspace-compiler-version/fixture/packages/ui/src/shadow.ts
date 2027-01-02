import { Panel } from 'widget'

export function shadowExample(): void {
  class Panel extends Error {}
  new Panel()
}

export class UnshadowedPanelView extends Panel {}
