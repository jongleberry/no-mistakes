import { DynamoDBClient, GetItemCommand } from '@aws-sdk/client-dynamodb'

const client = new DynamoDBClient({})

async function fetch(id: string) {
  return client.send(new GetItemCommand({ TableName: 't', Key: { tenantId: { S: id } } }))
}
let swapped = async (id: string) =>
  client.send(new GetItemCommand({ TableName: 't', Key: { tenantId: { S: id } } }))
swapped = other
var twice = async (id: string) =>
  client.send(new GetItemCommand({ TableName: 't', Key: { tenantId: { S: id } } }))
var twice = other

export async function hidden(fetch: (id: string) => unknown, id: string) {
  await fetch(id) // report: unanalyzable
}
export async function nested(id: string) {
  const fetch = other
  await fetch(id) // report: unanalyzable
}
export async function changed(id: string) {
  await swapped(id) // report: unanalyzable
  await twice(id) // report: unanalyzable
}
export async function defined(id: string) {
  await fetch(id)
}
