import { openClient } from '@example/storage/clients'
import { begin, pool } from '@example/storage'

export async function withHandoff() {
  const client = await openClient(pool)
  try {
    await client.query('/* before */ TRUNCATE demo_records')
    {
      await using tx = await begin({ client })
      await tx('SELECT 1')
    }
    await client.query('/* after */ TRUNCATE demo_records')
  } finally {
    client.release()
  }
}

export async function withoutHandoff() {
  const client = await openClient(pool)
  await client.query('/* ordinary */ TRUNCATE demo_records')
}

export async function returnedClosure() {
  const client = await openClient(pool)
  return async () => {
    await client.query('/* closure */ TRUNCATE demo_records')
    client.release()
  }
}

export async function loopHandoff(repeat: () => boolean) {
  const client = await openClient(pool)
  await client.query('/* before loop */ TRUNCATE demo_records')
  while (repeat()) {
    await client.query('/* loop back edge */ TRUNCATE demo_records')
    await using tx = await begin({ client })
    await tx('SELECT 1')
  }
}

export async function returnedObject() {
  const client = await openClient(pool)
  await client.query('/* before return */ TRUNCATE demo_records')
  return {
    client,
    run: () => client.query(`/* returned method */ TRUNCATE demo_records`),
  }
}

export async function dynamicArgument(tableName: string) {
  const client = await openClient(pool)
  await using tx = await begin({ client })
  await tx('SELECT 1')
  await client.query(`TRUNCATE ${tableName}`)
}

export async function replacedMethod() {
  const client = await openClient(pool)
  client.query = async (_text: string) => {}
  await client.query('TRUNCATE demo_records')
}

export async function mutatedMethod() {
  const client = await openClient(pool)
  Object.assign(client, { query: async (_text: string) => {} })
  await client.query('TRUNCATE demo_records')
}

export async function allowedQuery() {
  const client = await openClient(pool)
  await using tx = await begin({ client })
  await tx('SELECT 1')
  await client.query('UPDATE demo_records SET score = $1 WHERE id = $2', [1, 2])
}

export async function replacedThroughOptions() {
  const client = await openClient(pool)
  const options = { client }
  await begin(options)
  options.client.query = async (_text: string) => {}
  await client.query('TRUNCATE demo_records')
}
