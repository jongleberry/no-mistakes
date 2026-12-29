import { connect } from "ticket-driver"

export { dispatch, inspectParcel, type Ledger } from "ticket-driver"

export async function openLedger() {
  const pool = await connect()
  return await pool.session()
}
