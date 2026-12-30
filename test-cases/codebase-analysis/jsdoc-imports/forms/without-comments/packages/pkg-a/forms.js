import User from "./user-model.js";


export function opt(entry) { return entry; }


export function rest(...entries) { return entries; }


export const star = { item: { c: 1 }, meta: null };


export const fn = () => ({ e: 1 });


export const plain = { importName: "x", value: null };



export const desc = { f: 1 };





export const multiNs = { g: 1 };






export const wrapped = { h: 1 };


export const enumObj = {};







export const nextLine = { j: 1 };


export function postfixQEq(v) { return v; }


export function dotQ(v) { return v; }


export const unbraced = { m: 1 };


export function save(dto) { return new User(dto); }
