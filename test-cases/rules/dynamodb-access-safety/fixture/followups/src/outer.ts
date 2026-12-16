import { DynamoDBClient, QueryCommand, BatchWriteItemCommand, paginateQuery } from "@aws-sdk/client-dynamodb";
const client = new DynamoDBClient({});
async function preserved(input) {
  let result = await client.send(new QueryCommand(input));
  result = { ...result, Items: transform(result.Items) };
  return result;
}
async function replaced(input) {
  let result = await client.send(new QueryCommand(input));
  result = { ...result, Items: transform(result.Items), LastEvaluatedKey: undefined };
  return result;
}
async function rounds(original) {
  let queue = original;
  for (let round = 0; round < 3; round++) {
    for (let i = 0; i < 2; i++) {
      const answer = await client.send(new BatchWriteItemCommand({ RequestItems: queue }));
      queue = answer.UnprocessedItems;
      await delay(i);
    }
    queue = original;
  }
}
async function completed(original) {
  let queue = original;
  for (let round = 0; round < 3; round++) {
    for (let i = 0; i < 2; i++) {
      const answer = await client.send(new BatchWriteItemCommand({ RequestItems: queue }));
      queue = answer.UnprocessedItems;
      await delay(i);
    }
  }
  queue = original;
}
async function bypass(input) {
  let i = 0;
  pages: for await (const page of paginateQuery({ client }, input)) {
    for (let i = 0; i < page.Items.length; i++) {
      if (!valid(page.Items[i])) continue pages;
    }
    i++;
    if (i >= 4) break;
  }
}
async function localContinue(input) {
  let i = 0;
  for await (const page of paginateQuery({ client }, input)) {
    items: for (let i = 0; i < page.Items.length; i++) {
      if (!valid(page.Items[i])) continue items;
      if (!ready(page.Items[i])) continue;
    }
    i++;
    if (i >= 4) break;
  }
}
async function skip(input) {
  let i = 0;
  for await (const page of paginateQuery({ client }, input)) {
    if (!valid(page)) continue;
    i++;
    if (i >= 4) break;
  }
}
