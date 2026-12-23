import { DynamoDBClient, GetItemCommand, QueryCommand, ScanCommand } from '@aws-sdk/client-dynamodb'

const client = new DynamoDBClient({})

async function read(id: string) {
  return client.send(new GetItemCommand({ TableName: 't', Key: { tenantId: { S: id } } }))
}
export const readArrow = async (id: string) =>
  client.send(new GetItemCommand({ TableName: 't', Key: { tenantId: { S: id } } }))
async function list() {
  return client.send(new QueryCommand({ TableName: 't', KeyConditionExpression: 'tenantId = :t', Limit: 1 }))
}
async function untenanted(id: string) {
  return client.send(new GetItemCommand({ TableName: 't', Key: { id: { S: id } } })) // report: missing-tenant-key
}
async function scanAll() {
  return client.send(new ScanCommand({ TableName: 't' })) // report: scan
}
async function audited(id: string) {
  return client.send(new GetItemCommand({ TableName: 't', Key: { tenantId: { S: id } } }))
}
async function through(id: string) {
  return read(id)
}

export async function callers(id: string, ids: string[]) {
  await read(id)
  await readArrow(id)
  await list()
  await untenanted(id)
  await scanAll() // report: scan
  await through(id)
  for (const each of ids) {
    await read(each) // report: per-row-read
  }
  await audited(id) // report: unanalyzable
  await forward(new GetItemCommand({ TableName: 't', Key: { id: { S: id } } })) // report: missing-tenant-key
  await read(new GetItemCommand({ TableName: 't', Key: { id: { S: id } } })) // report: missing-tenant-key
}
