import { DynamoDBClient, QueryCommand, BatchWriteItemCommand, paginateQuery } from "@aws-sdk/client-dynamodb";
const client = new DynamoDBClient({});
async function reassign(input) {
  let result = await client.send(new QueryCommand(input));
  result = { Items: result.Items };
  consume(result);
}
async function retry(queue, next) {
  for (let i = 0; i < 4; i++) {
    const answer = await client.send(new BatchWriteItemCommand({ RequestItems: queue }));
    queue = answer.UnprocessedItems;
    for (let i = 0; i < 2; i++) consume(i);
    await delay(i);
  }
  queue = next;
  consume(queue);
}
async function nested(input) {
  let count = 0;
  for await (const page of paginateQuery({ client }, input)) {
    for (let count = 0; count < 2; count++) consume(page);
    count++;
    if (count >= 4) break;
  }
}
async function lexical(input, record, values) {
  let count = 0;
  for await (const page of paginateQuery({ client }, input)) {
    for (let count in record) consume(count);
    for (const count of values) consume(count);
    { const count = page; consume(count); }
    count++;
    if (count >= 4) break;
  }
}
async function reset(input, flag) {
  let count = 0;
  for await (const page of paginateQuery({ client }, input)) {
    if (flag) { count = 0; }
    count++;
    if (count >= 4) break;
    consume(page);
  }
}
