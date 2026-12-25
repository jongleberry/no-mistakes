import { DynamoDBClient, paginateQuery, QueryCommand, ScanCommand } from "@aws-sdk/client-dynamodb";

const client = new DynamoDBClient({});

const NO_FILTER = undefined;
let configuredFilter = undefined;

export function configure(expression: string) {
  configuredFilter = expression;
}

export function parameter(filter: string) {
  return client.send(new QueryCommand({ TableName: "orders", KeyConditionExpression: "pk = :pk", FilterExpression: filter }));
}

export function shorthand(FilterExpression: string) {
  return client.send(new QueryCommand({ TableName: "orders", KeyConditionExpression: "pk = :pk", FilterExpression }));
}

export function localVariable(build: () => string) {
  const filter = build();
  return client.send(new QueryCommand({ TableName: "orders", KeyConditionExpression: "pk = :pk", FilterExpression: filter }));
}

export function functionCall(build: () => string) {
  return client.send(new QueryCommand({ TableName: "orders", KeyConditionExpression: "pk = :pk", FilterExpression: build() }));
}

export function conditional(openOnly: boolean) {
  return client.send(new QueryCommand({ TableName: "orders", KeyConditionExpression: "pk = :pk", FilterExpression: openOnly ? "amount > :min" : undefined }));
}

export function assignedInBranch(openOnly: boolean) {
  let filter: string | undefined;
  if (openOnly) {
    filter = "amount > :min";
  }
  return client.send(new QueryCommand({ TableName: "orders", KeyConditionExpression: "pk = :pk", FilterExpression: filter }));
}

export function assignedInCallback(statuses: string[]) {
  let filter: string | undefined;
  statuses.forEach((status) => {
    filter = status;
  });
  return client.send(new QueryCommand({ TableName: "orders", KeyConditionExpression: "pk = :pk", FilterExpression: filter }));
}

export function assignedByAnotherFunction() {
  return client.send(new QueryCommand({ TableName: "orders", KeyConditionExpression: "pk = :pk", FilterExpression: configuredFilter }));
}

export function member(options: { filter?: string }) {
  return client.send(new QueryCommand({ TableName: "orders", KeyConditionExpression: "pk = :pk", FilterExpression: options.filter }));
}

export function inputVariable(filter: string) {
  const input = { TableName: "orders", KeyConditionExpression: "pk = :pk", FilterExpression: filter };
  return client.send(new QueryCommand(input));
}

export function memberAssigned(filter: string) {
  const input = { TableName: "orders", KeyConditionExpression: "pk = :pk" };
  input.FilterExpression = filter;
  return client.send(new QueryCommand(input));
}

export function cleanExplicitUndefined() {
  return client.send(new QueryCommand({ TableName: "orders", KeyConditionExpression: "pk = :pk", FilterExpression: undefined }));
}

export function cleanExplicitNull() {
  return client.send(new QueryCommand({ TableName: "orders", KeyConditionExpression: "pk = :pk", FilterExpression: null }));
}

export function cleanVoid() {
  return client.send(new QueryCommand({ TableName: "orders", KeyConditionExpression: "pk = :pk", FilterExpression: void 0 }));
}

export function cleanConstUndefined() {
  return client.send(new QueryCommand({ TableName: "orders", KeyConditionExpression: "pk = :pk", FilterExpression: NO_FILTER }));
}

export function cleanLocalNull() {
  const filter = null;
  return client.send(new QueryCommand({ TableName: "orders", KeyConditionExpression: "pk = :pk", FilterExpression: filter }));
}

export function cleanNeverAssigned() {
  let filter: string | undefined;
  return client.send(new QueryCommand({ TableName: "orders", KeyConditionExpression: "pk = :pk", FilterExpression: filter }));
}

export function cleanNoFilter() {
  return client.send(new QueryCommand({ TableName: "orders", KeyConditionExpression: "pk = :pk" }));
}

export function cleanLaterUndefined(filter: string) {
  return client.send(new QueryCommand({ TableName: "orders", KeyConditionExpression: "pk = :pk", ...{ FilterExpression: filter }, FilterExpression: undefined }));
}

export function cleanSortKey(filter: string) {
  return client.send(new QueryCommand({ TableName: "orders", KeyConditionExpression: "pk = :pk AND begins_with(sk, :sk)", FilterExpression: filter }));
}

export function hiddenBySpread(filter: string, rest: object) {
  return client.send(new QueryCommand({ TableName: "orders", KeyConditionExpression: "pk = :pk", FilterExpression: filter, ...rest }));
}

export function localLiteral() {
  const filter = "amount > :min";
  return client.send(new QueryCommand({ TableName: "orders", KeyConditionExpression: "pk = :pk", FilterExpression: filter }));
}

export function templateWithValue(field: string) {
  return client.send(new QueryCommand({ TableName: "orders", KeyConditionExpression: "pk = :pk", FilterExpression: `${field} > :min` }));
}

export function joined(parts: string[]) {
  return client.send(new QueryCommand({ TableName: "orders", KeyConditionExpression: "pk = :pk", FilterExpression: parts.join(" AND ") }));
}

export async function paginator(filter: string) {
  const pages = paginateQuery({ client, pageSize: 25 }, { TableName: "orders", KeyConditionExpression: "pk = :pk", FilterExpression: filter });
  for await (const page of pages) {
    return page.Items;
  }
}

export function cleanDeleted(filter: string) {
  const input = { TableName: "orders", KeyConditionExpression: "pk = :pk", FilterExpression: filter };
  delete input.FilterExpression;
  return client.send(new QueryCommand(input));
}

export function cleanUnknownKeyCondition(condition: string, filter: string) {
  return client.send(new QueryCommand({ TableName: "orders", KeyConditionExpression: condition, FilterExpression: filter }));
}

export function cleanScan(filter: string) {
  return client.send(new ScanCommand({ TableName: "orders", FilterExpression: filter }));
}

export function cleanMemberSetUndefined(filter: string) {
  const input = { TableName: "orders", KeyConditionExpression: "pk = :pk", FilterExpression: filter };
  input.FilterExpression = undefined;
  return client.send(new QueryCommand(input));
}

export function cleanMemberSetVoid(filter: string) {
  const input = { TableName: "orders", KeyConditionExpression: "pk = :pk", FilterExpression: filter };
  input["FilterExpression"] = void 0;
  return client.send(new QueryCommand(input));
}

export function cleanMemberSetNull(filter: string) {
  const input = { TableName: "orders", KeyConditionExpression: "pk = :pk", FilterExpression: filter };
  input.FilterExpression = null;
  return client.send(new QueryCommand(input));
}

export function memberSetAgain(filter: string) {
  const input = { TableName: "orders", KeyConditionExpression: "pk = :pk", FilterExpression: undefined };
  input.FilterExpression = undefined;
  input.FilterExpression = filter;
  return client.send(new QueryCommand(input));
}

export function memberKept(filter: string) {
  const input = { TableName: "orders", KeyConditionExpression: "pk = :pk", FilterExpression: filter };
  input.FilterExpression ??= undefined;
  return client.send(new QueryCommand(input));
}

export function closureBeforeAssignment(value: string) {
  let filter: string | undefined;
  const run = () => client.send(new QueryCommand({ TableName: "orders", KeyConditionExpression: "pk = :pk", FilterExpression: filter }));
  filter = value;
  return run();
}

export function functionBeforeAssignment(value: string) {
  let filter: string | null = null;
  function run() {
    return client.send(new QueryCommand({ TableName: "orders", KeyConditionExpression: "pk = :pk", FilterExpression: filter }));
  }
  filter = value;
  return run();
}

let lateFilter: string | undefined;

export function beforeModuleAssignment() {
  return client.send(new QueryCommand({ TableName: "orders", KeyConditionExpression: "pk = :pk", FilterExpression: lateFilter }));
}

lateFilter = process.env.ORDER_FILTER;

export function cleanClosureNeverAssigned() {
  let filter: string | undefined;
  const run = () => client.send(new QueryCommand({ TableName: "orders", KeyConditionExpression: "pk = :pk", FilterExpression: filter }));
  return run();
}

export function cleanClosureBesideSameName(value: string) {
  let filter: string | undefined;
  const run = () => client.send(new QueryCommand({ TableName: "orders", KeyConditionExpression: "pk = :pk", FilterExpression: filter }));
  if (value) {
    let filter = "";
    filter = value;
    console.log(filter);
  }
  return run();
}

export function cleanReadBeforeAssignment(value: string) {
  let filter: string | undefined;
  const first = client.send(new QueryCommand({ TableName: "orders", KeyConditionExpression: "pk = :pk", FilterExpression: filter }));
  filter = value;
  return [first, filter];
}

export function memberSetByAnotherFunction(filter: string) {
  const input = { TableName: "orders", KeyConditionExpression: "pk = :pk", FilterExpression: filter };
  input.FilterExpression = undefined;
  const add = () => {
    input.FilterExpression = filter;
  };
  add();
  return client.send(new QueryCommand(input));
}

export function memberDeletedAndSetByAnotherFunction(filter: string) {
  const input = { TableName: "orders", KeyConditionExpression: "pk = :pk", FilterExpression: filter };
  delete input.FilterExpression;
  function add() {
    (input as Record<string, unknown>)["FilterExpression"] = filter;
  }
  add();
  return client.send(new QueryCommand(input));
}

export function closureBeforeMemberSet(filter: string) {
  const input = { TableName: "orders", KeyConditionExpression: "pk = :pk", FilterExpression: filter };
  input.FilterExpression = undefined;
  const run = () => client.send(new QueryCommand(input));
  input.FilterExpression = filter;
  return run();
}

export async function memberSetForNextRound(filters: string[]) {
  const input = { TableName: "orders", KeyConditionExpression: "pk = :pk", FilterExpression: "" };
  input.FilterExpression = null;
  for (const filter of filters) {
    await client.send(new QueryCommand(input));
    input.FilterExpression = filter;
  }
}

export async function memberSetForNextCountedRound(filters: string[]) {
  const input = { TableName: "orders", KeyConditionExpression: "pk = :pk", FilterExpression: "" };
  input.FilterExpression = undefined;
  for (let round = 0; round < filters.length; round += 1) {
    await client.send(new QueryCommand(input));
    input.FilterExpression = filters[round];
  }
}

export function closureBeforeUnpacking(pair: string[]) {
  let filter: string | undefined;
  let rest: string | undefined;
  const run = () => client.send(new QueryCommand({ TableName: "orders", KeyConditionExpression: "pk = :pk", FilterExpression: filter }));
  [filter, rest] = pair;
  return [run(), rest];
}

export function cleanMemberSetByAnotherFunction(filter: string) {
  const input = { TableName: "orders", KeyConditionExpression: "pk = :pk", FilterExpression: filter, Limit: 10 };
  input.FilterExpression = undefined;
  const limit = () => {
    input.Limit = 5;
    input.FilterExpression = undefined;
  };
  limit();
  return client.send(new QueryCommand(input));
}

export function cleanClosureAfterMemberSet(filter: string) {
  const input = { TableName: "orders", KeyConditionExpression: "pk = :pk", FilterExpression: "" };
  input.FilterExpression = filter;
  console.log(input);
  input.FilterExpression = undefined;
  const run = () => client.send(new QueryCommand(input));
  return run();
}

export async function cleanMemberClearedEachRound(filters: string[]) {
  const input = { TableName: "orders", KeyConditionExpression: "pk = :pk", FilterExpression: "" };
  for (const filter of filters) {
    input.FilterExpression = undefined;
    await client.send(new QueryCommand(input));
    input.FilterExpression = filter;
  }
}

export function cleanMemberReadBeforeSet(filter: string) {
  const input = { TableName: "orders", KeyConditionExpression: "pk = :pk", FilterExpression: "" };
  input.FilterExpression = undefined;
  const first = client.send(new QueryCommand(input));
  input.FilterExpression = filter;
  return [first, input];
}

export function cleanClosureBeforeReset() {
  let filter: string | undefined;
  const run = () => client.send(new QueryCommand({ TableName: "orders", KeyConditionExpression: "pk = :pk", FilterExpression: filter }));
  filter = undefined;
  return run();
}

export function cleanClosureBeforeResetToNull() {
  let filter: string | null = null;
  const run = () => client.send(new QueryCommand({ TableName: "orders", KeyConditionExpression: "pk = :pk", FilterExpression: filter }));
  filter = null;
  filter = void 0;
  return run();
}
