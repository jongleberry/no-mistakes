// One transaction for each helper of `helper-arguments.mts`.
import { beginTransaction } from '@app/db'
import {
  boundOptions,
  callbackSql,
  callSql,
  chosenOptions,
  heldSql,
  importedSql,
  nestedOptions,
  packageText,
  propertySql,
  quietValues,
  renamedSql,
  spreadOptions,
  staticSql,
  templateValue,
} from './helper-arguments.mts'

export async function a(id: string) {
  await using query = await beginTransaction()
  await callSql(query, id) // call
}
export async function b() {
  await using query = await beginTransaction()
  await propertySql(query) // property
}
export async function c(id: string) {
  await using query = await beginTransaction()
  await heldSql(query, id) // held call
}
export async function d() {
  await using query = await beginTransaction()
  await importedSql(query) // imported
}
export async function e() {
  await using query = await beginTransaction()
  await renamedSql(query) // renamed
}
export async function f() {
  await using query = await beginTransaction()
  await packageText(query) // package
}
export async function g(id: string) {
  await using query = await beginTransaction()
  await templateValue(query, id) // template option
}
export async function h() {
  await using query = await beginTransaction()
  await spreadOptions(query, {}) // spread option
}
export async function i() {
  await using query = await beginTransaction()
  await boundOptions(query) // held options
}
export async function j(flag: boolean) {
  await using query = await beginTransaction()
  await chosenOptions(query, flag) // conditional options
}
export async function k() {
  await using query = await beginTransaction()
  await nestedOptions(query) // nested options
}
export async function l(id: string) {
  await using query = await beginTransaction()
  await quietValues(query, id) // quiet values
}
export async function m(id: string) {
  await using query = await beginTransaction()
  await callbackSql(query, id) // callback
}
export async function n() {
  await using query = await beginTransaction()
  await staticSql(query) // static
}
