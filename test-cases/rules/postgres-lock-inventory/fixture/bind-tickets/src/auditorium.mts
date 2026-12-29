import { openLedger } from "parcel-store"
import { visit, divide } from "ticket-events"
import sql from "sql-template-strings"
import { seating } from "./prepare.mts"
import { arrange } from "./queries.mts"

export async function auditorium() {
  await using run = await openLedger()
  const plan = await seating(run)
  const { rows: names } = await run(sql`SELECT code FROM parcels`)
  await visit(async () => {
    const tickets = []
    for (const people of divide(names, 5)) {
      const result = await run(arrange(plan.chair, plan.room, people, []))
      tickets.push(...result.rows)
    }
    return tickets
  })
}
