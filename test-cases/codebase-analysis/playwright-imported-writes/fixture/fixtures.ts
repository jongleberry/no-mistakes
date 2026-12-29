import { test as base } from '@playwright/test'
import './write'
import { photo, stable } from './options'

export const changed = base.extend(photo)
export const unchanged = base.extend(stable)
