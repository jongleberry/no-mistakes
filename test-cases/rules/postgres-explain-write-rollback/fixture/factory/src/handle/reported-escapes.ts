import { beginHeld } from "@acme/db";
import { finishElsewhere, holder, sink } from "./outside";

export async function passedAlong() {
  const transaction = await beginHeld();
  try {
    await transaction("EXPLAIN ANALYZE DELETE FROM users");
    await finishElsewhere(transaction);
  } finally {
    await transaction.rollback();
  }
}

export async function storedInObject() {
  const transaction = await beginHeld();
  try {
    await transaction("EXPLAIN ANALYZE DELETE FROM users");
    sink({ transaction });
  } finally {
    await transaction.rollback();
  }
}

export async function assignedAway() {
  const transaction = await beginHeld();
  try {
    await transaction("EXPLAIN ANALYZE DELETE FROM users");
    holder.current = transaction;
  } finally {
    await transaction.rollback();
  }
}

export async function secondName() {
  const transaction = await beginHeld();
  try {
    await transaction("EXPLAIN ANALYZE DELETE FROM users");
    const same = transaction;
    await same.commit();
  } finally {
    await transaction.rollback();
  }
}

export async function extractedMethod() {
  const transaction = await beginHeld();
  try {
    await transaction("EXPLAIN ANALYZE DELETE FROM users");
    const end = transaction.commit;
    await end();
  } finally {
    await transaction.rollback();
  }
}

export async function calledThroughCall() {
  const transaction = await beginHeld();
  try {
    await transaction("EXPLAIN ANALYZE DELETE FROM users");
    await transaction.commit.call(transaction);
  } finally {
    await transaction.rollback();
  }
}

export async function dynamicMethod(method: "commit") {
  const transaction = await beginHeld();
  try {
    await transaction("EXPLAIN ANALYZE DELETE FROM users");
    await transaction[method]();
  } finally {
    await transaction.rollback();
  }
}

export async function otherProperty() {
  const transaction = await beginHeld();
  try {
    await transaction("EXPLAIN ANALYZE DELETE FROM users");
    await transaction.raw.query("COMMIT");
  } finally {
    await transaction.rollback();
  }
}

export async function clientPassedAlong() {
  const transaction = await beginHeld();
  try {
    await transaction("EXPLAIN ANALYZE DELETE FROM users");
    await finishElsewhere(transaction.client);
  } finally {
    await transaction.rollback();
  }
}

export async function clientAliasPassedAlong() {
  const transaction = await beginHeld();
  const { client } = transaction;
  try {
    await transaction("EXPLAIN ANALYZE DELETE FROM users");
    await finishElsewhere(client);
  } finally {
    await transaction.rollback();
  }
}

export async function mutableClientAlias() {
  const transaction = await beginHeld();
  let client = transaction.client;
  try {
    await transaction("EXPLAIN ANALYZE DELETE FROM users");
  } finally {
    await transaction.rollback();
  }
}

export async function restDestructure() {
  const transaction = await beginHeld();
  const { client, ...rest } = transaction;
  try {
    await transaction("EXPLAIN ANALYZE DELETE FROM users");
  } finally {
    await transaction.rollback();
  }
}

export async function destructuredRollback() {
  const transaction = await beginHeld();
  const { rollback } = transaction;
  try {
    await transaction("EXPLAIN ANALYZE DELETE FROM users");
  } finally {
    await rollback();
  }
}

export async function closureCapture() {
  const transaction = await beginHeld();
  try {
    await transaction("EXPLAIN ANALYZE DELETE FROM users");
    await Promise.all([1].map(() => transaction.commit()));
  } finally {
    await transaction.rollback();
  }
}

export async function hoistedCapture() {
  const transaction = await beginHeld();
  async function never() {}
  try {
    await transaction("EXPLAIN ANALYZE DELETE FROM users");
    await later();
  } finally {
    await transaction.rollback();
  }

  async function later() {
    await transaction.commit();
  }
}

export async function capturedBeforeDeclaration() {
  async function early() {
    await transaction.commit();
  }
  const transaction = await beginHeld();
  try {
    await transaction("EXPLAIN ANALYZE DELETE FROM users");
    await early();
  } finally {
    await transaction.rollback();
  }
}

export async function reassigned(other: never) {
  let transaction = await beginHeld();
  try {
    await transaction("EXPLAIN ANALYZE DELETE FROM users");
    transaction = other;
  } finally {
    await transaction.rollback();
  }
}

export async function returnedHandle() {
  const transaction = await beginHeld();
  try {
    await transaction("EXPLAIN ANALYZE DELETE FROM users");
    return transaction;
  } finally {
    await transaction.rollback();
  }
}

export async function spreadHandle() {
  const transaction = await beginHeld();
  try {
    await transaction("EXPLAIN ANALYZE DELETE FROM users");
    sink({ ...transaction });
  } finally {
    await transaction.rollback();
  }
}

export async function capturedByClassField() {
  const transaction = await beginHeld();
  try {
    await transaction("EXPLAIN ANALYZE DELETE FROM users");
    class Later {
      end = transaction.commit();
    }
    sink(new Later());
  } finally {
    await transaction.rollback();
  }
}
