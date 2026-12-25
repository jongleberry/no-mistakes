import { read } from 'db'
import { build as make } from './build.mts'
import { build } from './barrel.mts'
import { buildLet, buildMutated, buildSpread, buildLoaded, buildParameter, buildShadowedByParameter, buildShadowedByLocal } from './origins-build.mts'
export function aliasedImport() { const q = make(); return read(q.text, q.values) }
export function oneReExport() { const q = build(); return read(q.text, q.values) }
export function letUnproven() { const q = buildLet(); return read(q.text, q.values) }
export function mutatedUnproven() { const q = buildMutated(); return read(q.text, q.values) }
export function spreadUnproven() { const q = buildSpread(); return read(q.text, q.values) }
export function loadedUnproven() { const q = buildLoaded(); return read(q.text, q.values) }
export function parameterUnproven(names: string[]) { const q = buildParameter(names); return read(q.text, q.values) }
export function shadowedParameterUnproven(names: string[]) { const q = buildShadowedByParameter(names); return read(q.text, q.values) }
export function shadowedLocalUnproven() { const q = buildShadowedByLocal(); return read(q.text, q.values) }
