import { DynamoDBClient, QueryCommand, BatchWriteItemCommand, paginateQuery } from "@aws-sdk/client-dynamodb";
const client = new DynamoDBClient({});
async function deleted(input) {
  let page = await client.send(new QueryCommand(input));
  page = { ...page, Items: transform(page.Items) };
  delete page.LastEvaluatedKey;
  return page;
}
async function overwritten(input) {
  const page = await client.send(new QueryCommand(input));
  consume(page.Items);
  page["LastEvaluatedKey"] = undefined;
  return page;
}
async function accounts(inputs) {
  accounts: for (const input of inputs) {
    let count = 0;
    pages: inner: for await (const page of paginateQuery({ client }, input)) {
      if (done(page)) continue accounts;
      count++;
      if (count >= 4) break;
    }
  }
}
async function retries(accounts) {
  for (const account of accounts) {
    {
      let queue = account.orders;
      for (let i = 0; i < 4; i++) {
        const result = await client.send(new BatchWriteItemCommand({ RequestItems: queue }));
        queue = result.UnprocessedItems;
        await delay(i);
      }
    }
    {
      let queue = account.refunds;
      for (let i = 0; i < 4; i++) {
        const result = await client.send(new BatchWriteItemCommand({ RequestItems: queue }));
        queue = result.UnprocessedItems;
        await delay(i);
      }
    }
  }
}
async function shadow(original) {
  let queue = original;
  for (let i = 0; i < 4; i++) {
    const result = await client.send(new BatchWriteItemCommand({ RequestItems: queue }));
    {
      let queue;
      queue = result.UnprocessedItems;
      log(queue);
    }
    queue = original;
    await delay(i);
  }
}
