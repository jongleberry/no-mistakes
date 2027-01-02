interface Execute {
  <Row>(statement: unknown): Promise<{ rows: Row[] }>
}

export type TransactionQuery = Execute & { clientId: number }
