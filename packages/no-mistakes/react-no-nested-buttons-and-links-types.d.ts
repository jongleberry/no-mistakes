import type { Unanalyzable } from "./traversal-types";

/** Options for the react-no-nested-buttons-and-links check rule. */
export interface ReactNoNestedButtonsAndLinksOptions {
  /** Also report other interactive, focusable, and editable descendants inside buttons and linked anchors. Defaults to false. */
  checkInteractiveDescendants?: boolean;
  /** How to report dynamic, spread-overwritten, or otherwise unproven shapes (defaults to `"advise"`). */
  unanalyzable?: Unanalyzable;
}
