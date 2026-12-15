import { DynamoDBClient, QueryCommand, BatchWriteItemCommand, paginateQuery } from "@aws-sdk/client-dynamodb";
const client = new DynamoDBClient({});
async function pages(input, work) {
  const first = await client.send(new QueryCommand(input));
  consume(first.LastEvaluatedKey);
  const second = await client.send(new QueryCommand(input));
  consume(second.Items);
  for await (const page of paginateQuery({ client }, input)) {
    for (let i = 0; i < 2; i++) consume(page);
  }
  while (work) {
    const answer = await client.send(new BatchWriteItemCommand({ RequestItems: work }));
    work = answer.UnprocessedItems;
  }
}

async function bounded(input, queue) {
  let count = 0;
  for await (const page of paginateQuery({ client }, input)) {
    count++;
    if (count >= 4) break;
    consume(page);
  }
  for (let i = 0; i < 4; i++) {
    const result = await client.send(new BatchWriteItemCommand({ RequestItems: queue }));
    queue = result.UnprocessedItems;
    await delay(i);
  }
}

async function transformed(queue) {
  for (let i = 0; i < 4; i++) {
    const response = await client.send(new BatchWriteItemCommand({ RequestItems: queue }));
    queue = rebuild(response.UnprocessedItems);
    await delay(i);
  }
}
