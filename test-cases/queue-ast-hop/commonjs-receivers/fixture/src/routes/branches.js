import axios from "axios";
function conditional() {
  let a = axios.create();
  let b = new Map();
  if (ok) {
    a = new Map();
    b = axios.create();
  }
  a.get("/a");
  b.get("/b");
}
function repeat() {
  let a = axios.create();
  let b = new Map();
  while (ok) {
    a = new Map();
    b = axios.create();
  }
  a.get("/a");
  b.get("/b");
}
function count() {
  let a = axios.create();
  let b = new Map();
  for (let i = 0; i < n; i++) {
    a = new Map();
    b = axios.create();
  }
  a.get("/a");
  b.get("/b");
}
function keys() {
  let a = axios.create();
  let b = new Map();
  for (const key in data) {
    a = new Map();
    b = axios.create();
  }
  a.get("/a");
  b.get("/b");
}
function items() {
  let a = axios.create();
  let b = new Map();
  for (const item of data) {
    a = new Map();
    b = axios.create();
  }
  a.get("/a");
  b.get("/b");
}
function closure() {
  let a = axios.create();
  let b = new Map();
  function change() {
    a = new Map();
    b = axios.create();
  }
  a.get("/a");
  b.get("/b");
}
function arrow() {
  let a = axios.create();
  let b = new Map();
  const change = () => {
    a = new Map();
    b = axios.create();
  };
  a.get("/a");
  b.get("/b");
}
