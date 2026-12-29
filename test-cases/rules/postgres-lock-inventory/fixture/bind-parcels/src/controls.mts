import { sql } from "parcel-store"

export async function bundle() {
  const packet = { seal: sql`FOR UPDATE` }
  return packet
}

export async function altered() {
  const packet = { seal: "paper" }
  packet.seal = sql`FOR UPDATE`
  return packet
}
