import { render } from "plain"
import { render as other } from "conditional"
import type { render as erased } from "erased"
export const result = [render(), other()]
