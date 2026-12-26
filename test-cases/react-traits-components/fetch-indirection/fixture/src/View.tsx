import { Tea, Water } from "./index";

function Cup() {
  fetch("/cup");
  return <i />;
}

function load() {
  return fetch("/load");
}

const refill = () => fetch("/refill");

export function Local() {
  return <Cup />;
}

export function Barrel() {
  return <Tea />;
}

export function Helper() {
  load();
  return <i />;
}

export function Arrow() {
  refill();
  return <i />;
}

export function Shadow({ load }) {
  load();
  return <i />;
}

export function CleanBarrel() {
  return <Water />;
}

export { default as Mint } from "./Leaf";

function Mint() {
  return <i />;
}

function* brew() {
  yield fetch("/brew");
}

const pour = function* () {
  yield fetch("/pour");
};

function reset(load, refill) {
  load = undefined;
  ({ refill } = {});
}

function model() {
  return class {
    data = fetch("/later");
    more = refill();
  };
}

export function Clean() {
  model();
  brew();
  pour();
  return <button onClick={refill}><Mint /></button>;
}

export function Deferred() {
  return <button onClick={() => refill()} />;
}

function prepare() {
  return () => fetch("/later");
}

export function Prepared() {
  return <button onClick={prepare()} />;
}
