import { query } from 'db'
import { letNames, mutatedNames, names, plainNames } from './issue-8541-names.mts'

export async function create() {
  for (const table of names) {
    await query(`CREATE TABLE ${table}__default PARTITION OF ${table} DEFAULT`)
  }
}

// Losing twin 1: mutated in exporter
export async function createMutated() {
  for (const table of mutatedNames) {
    await query(`CREATE TABLE ${table}__default PARTITION OF ${table} DEFAULT`)
  }
}

// Losing twin 2: exported with let
export async function createLet() {
  for (const table of letNames) {
    await query(`CREATE TABLE ${table}__default PARTITION OF ${table} DEFAULT`)
  }
}

// Losing twin 3: missing `as const`
export async function createPlain() {
  for (const table of plainNames) {
    await query(`CREATE TABLE ${table}__default PARTITION OF ${table} DEFAULT`)
  }
}

// Losing twin 4: non-const loop binding
export async function createLetLoop() {
  for (let table of names) {
    await query(`CREATE TABLE ${table}__default PARTITION OF ${table} DEFAULT`)
  }
}
