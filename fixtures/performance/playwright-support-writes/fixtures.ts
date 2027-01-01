import { test as base } from "@playwright/test"
import "./write"
import { options } from "./barrel"
export const first = base.extend(options)
export const second = first.extend({})
