import { equal } from 'node:assert/strict'
import { assertSetup, dispatch } from './assert-setup.mts'

function wrapper() { assertSetup() }
function defaultDispatch(result = dispatch('unowned')) { return result }
export function configuredHelper() { equal(1, 1); wrapper() }
export function configuredDispatch() { equal(1, 1); defaultDispatch() }
export function ordinaryHelper() { equal(1, 1); wrapper() }
export function ordinaryDispatch() { equal(1, 1); defaultDispatch() }
