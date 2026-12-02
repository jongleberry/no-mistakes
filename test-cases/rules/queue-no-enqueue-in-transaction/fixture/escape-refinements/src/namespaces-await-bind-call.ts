import { transaction } from '@sample/database'
import { beginTransaction } from '@sample/transactions'
import * as jobs from '@sample/jobs'
import { enqueue } from '@sample/jobs'
import * as utils from './utils'
import { formatReceipt, noop, type Job } from './utils'

declare function consume(value: unknown): void

function invoke(handler: (job: Job) => unknown, job: Job) {
  return handler(job)
}

function conditionalCleanPromiseExecutor(flag: boolean) {
  return new Promise<void>(flag ? () => {} : () => {})
}

function conditionalPublishingPromiseExecutor(flag: boolean, job: Job) {
  return new Promise<void>(
    flag
      ? resolve => {
          void enqueue(job)
          resolve()
        }
      : resolve => resolve(),
  )
}

function conditionalUnknownPromiseExecutor(
  flag: boolean,
  executor: (resolve: () => void) => void,
) {
  return new Promise<void>(flag ? () => {} : executor)
}

function passPublisherNamespace() {
  consume(jobs)
}

function passUnrelatedNamespace() {
  consume(utils)
}

async function returnAwaitedPublisher() {
  return await enqueue
}

async function returnAwaitedConditionalPublisher(flag: boolean) {
  return await (flag ? enqueue : formatReceipt)
}

async function returnAwaitedClean() {
  return await formatReceipt
}

function boundConditionalPublisher(flag: boolean, job: Job) {
  const run = invoke.bind(undefined, flag ? enqueue : noop)
  run(job)
}

function boundConditionalClean(flag: boolean, job: Job) {
  const run = invoke.bind(undefined, flag ? formatReceipt : noop)
  run(job)
}

function boundSpreadPrefixPublisher(flag: boolean, job: Job) {
  const run = invoke.bind(...([undefined, flag ? enqueue : noop] as const))
  run(job)
}

function callSpreadReceiverAndPublisher(job: Job) {
  invoke.call(...([null, enqueue, job] as const))
}

function callSpreadVariablePublisher(job: Job) {
  const args = [null, enqueue, job] as const
  invoke.call(...args)
}

function callSpreadReceiverAndClean(job: Job) {
  invoke.call(...([null, formatReceipt, job] as const))
}

function callEmptySpreadDropsThisArg(job: Job) {
  invoke.call(...([] as const), enqueue, formatReceipt, job)
}

function callOneElementSpreadKeepsFirstArg(job: Job) {
  invoke.call(...([undefined] as const), enqueue, job)
}

export async function callSpreadTransactionCases(
  job: Job,
  extra: readonly [() => unknown],
) {
  await transaction.call(...([null, 'call-spread-clean', () => formatReceipt(job)] as const))
  await transaction.call(...([null, 'call-spread-publish', () => enqueue(job)] as const))
  await transaction.call(...([null, 'call-spread-inner', ...extra] as const))
  await transaction.call(...([null, 'call-spread-tail'] as const), ...extra)
  await transaction.call(...([] as const), null, 'call-empty-clean', () => formatReceipt(job))
  await transaction.call(...([] as const), null, 'call-empty-publish', () => enqueue(job))
  await transaction.call(...([] as const), ...extra)
}

export async function namespacesAwaitBindAndCall(
  job: Job,
  flag: boolean,
  executor: (resolve: () => void) => void,
) {
  const tx = await beginTransaction()
  await conditionalCleanPromiseExecutor(flag)
  await conditionalPublishingPromiseExecutor(flag, job)
  await conditionalUnknownPromiseExecutor(flag, executor)
  passPublisherNamespace()
  passUnrelatedNamespace()
  consume(jobs)
  consume(utils)
  consume(await enqueue)
  consume(await formatReceipt)
  await returnAwaitedPublisher()
  await returnAwaitedConditionalPublisher(flag)
  await returnAwaitedClean()
  boundConditionalPublisher(flag, job)
  boundConditionalClean(flag, job)
  boundSpreadPrefixPublisher(flag, job)
  callSpreadReceiverAndPublisher(job)
  callSpreadVariablePublisher(job)
  callSpreadReceiverAndClean(job)
  callEmptySpreadDropsThisArg(job)
  callOneElementSpreadKeepsFirstArg(job)
  await tx.commit()
}
