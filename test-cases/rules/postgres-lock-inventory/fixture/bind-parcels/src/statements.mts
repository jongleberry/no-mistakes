import { sql } from "parcel-store"

const weight = 9
export function label(stamp, at: Date = new Date()) {
  return sql`SELECT ${stamp}, ${at}, ${weight}`
}

export function manifest(aisle, bin, codes, skipped) {
  return sql`SELECT ${aisle}, ${bin}, ${codes}, ${skipped}`
}

export function allCodes() { return sql`SELECT code FROM parcels` }
