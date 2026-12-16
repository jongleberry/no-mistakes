async function appendThrowCaught() {
  const page = await read({ limit: 25 });
  page.rows = page.rows.slice(0, 24);
  try {
    page.rows.push({ summary: true });
    throw new Error("preview");
  } catch {}
  return { hasNext: page.rows.length === 25 };
}
async function appendReturnFinally() {
  const page = await read({ limit: 25 });
  page.rows = page.rows.slice(0, 24);
  try {
    page.rows.push({ summary: true });
    return { hasNext: false };
  } finally {
    page.hasNext = page.rows.length === 25;
  }
}
async function appendThrowCatchReturns(preview) {
  const page = await read({ limit: 25 });
  page.rows = page.rows.slice(0, 24);
  try {
    if (preview) {
      page.rows.push({ summary: true });
      throw new Error("preview");
    }
  } catch {
    return { hasNext: false };
  }
  return { hasNext: page.rows.length === 25 };
}
async function appendThrowCheckInsideTry(preview) {
  const page = await read({ limit: 25 });
  page.rows = page.rows.slice(0, 24);
  try {
    if (preview) {
      page.rows.push({ summary: true });
      throw new Error("preview");
    }
    return { hasNext: page.rows.length === 25 };
  } catch {
    return { hasNext: false };
  }
}
async function appendThrowCheckInsideCatch() {
  const page = await read({ limit: 25 });
  page.rows = page.rows.slice(0, 24);
  try {
    page.rows.push({ summary: true });
    throw new Error("preview");
  } catch {
    return { hasNext: page.rows.length === 25 };
  }
}
async function appendThrowCatchContinuesLoop(modes) {
  const page = await read({ limit: 25 });
  page.rows = page.rows.slice(0, 24);
  for (const mode of modes) {
    try {
      if (mode === "preview") {
        page.rows.push({ summary: true });
        throw new Error("preview");
      }
      return { hasNext: page.rows.length === 25 };
    } catch {
      continue;
    }
  }
  return { hasNext: false };
}
async function appendThrowCatchBreaksSwitch(preview, recover) {
  const page = await read({ limit: 25 });
  page.rows = page.rows.slice(0, 24);
  switch (preview) {
    case true:
      try {
        page.rows.push({ summary: true });
        throw new Error("preview");
      } catch (error) {
        if (recover) break;
        throw error;
      }
  }
  return { hasNext: page.rows.length === 25 };
}
async function appendReturnFinallyBreaksSwitch(preview, recover) {
  const page = await read({ limit: 25 });
  page.rows = page.rows.slice(0, 24);
  switch (preview) {
    case true:
      try {
        page.rows.push({ summary: true });
        return { hasNext: false };
      } finally {
        if (recover) break;
      }
  }
  return { hasNext: page.rows.length === 25 };
}
async function appendNestedReturnOuterFinally(preview) {
  const page = await read({ limit: 25 });
  try {
    async function openPage() {
      page.rows = page.rows.slice(0, 24);
      if (preview) {
        page.rows.push({ summary: true });
        return { hasNext: false };
      }
      return { hasNext: page.rows.length === 25 };
    }
    return await openPage();
  } finally {
    if (preview) throw new Error("cleanup");
  }
}
async function appendThrowCatchFallbackReturn(modes) {
  const page = await read({ limit: 25 });
  page.rows = page.rows.slice(0, 24);
  for (const mode of modes) {
    try {
      if (mode === "preview") {
        page.rows.push({ summary: true });
        throw new Error("preview");
      }
      return { hasNext: page.rows.length === 25 };
    } catch {}
    const fallback = { hasNext: false };
    return fallback;
  }
}
async function appendThrowInOwnFinalizer(preview) {
  const page = await read({ limit: 25 });
  page.rows = page.rows.slice(0, 24);
  switch (preview) {
    case true:
      try {
        await read({ limit: 1 });
      } finally {
        if (page.rows.length === 0) break;
        page.rows.push({ summary: true });
        throw new Error("cleanup");
      }
  }
  return { hasNext: page.rows.length === 25 };
}
async function appendThrowCatchNestedRecovery(modes, retry) {
  const page = await read({ limit: 25 });
  page.rows = page.rows.slice(0, 24);
  for (const mode of modes) {
    try {
      try {
        if (mode === "preview") {
          page.rows.push({ summary: true });
          throw new Error("preview");
        }
        return { hasNext: page.rows.length === 25 };
      } catch (error) {
        if (retry) throw error;
      }
      const fallback = { hasNext: false };
      return fallback;
    } catch {}
  }
}
async function appendThrowOuterCatchFallbackReturn(modes, retry) {
  const page = await read({ limit: 25 });
  page.rows = page.rows.slice(0, 24);
  for (const mode of modes) {
    try {
      try {
        if (mode === "preview") {
          page.rows.push({ summary: true });
          throw new Error("preview");
        }
        return { hasNext: page.rows.length === 25 };
      } catch (error) {
        if (retry) throw error;
      }
    } catch {}
    const fallback = { hasNext: false };
    return fallback;
  }
}
async function appendThrowAwaitFallbackNestedRecovery(modes) {
  const page = await read({ limit: 25 });
  page.rows = page.rows.slice(0, 24);
  for (const mode of modes) {
    try {
      try {
        if (mode === "preview") {
          page.rows.push({ summary: true });
          throw new Error("preview");
        }
        return { hasNext: page.rows.length === 25 };
      } catch {}
      return await recover();
    } catch {}
  }
}
async function appendThrowAwaitFallbackWithoutRecovery(modes) {
  const page = await read({ limit: 25 });
  page.rows = page.rows.slice(0, 24);
  for (const mode of modes) {
    try {
      if (mode === "preview") {
        page.rows.push({ summary: true });
        throw new Error("preview");
      }
      return { hasNext: page.rows.length === 25 };
    } catch {}
    return await recover();
  }
}
async function appendThrowCatchRethrowWithoutRecovery(modes) {
  const page = await read({ limit: 25 });
  page.rows = page.rows.slice(0, 24);
  for (const mode of modes) {
    try {
      if (mode === "preview") {
        page.rows.push({ summary: true });
        throw new Error("preview");
      }
      return { hasNext: page.rows.length === 25 };
    } catch (error) {
      throw error;
    }
  }
}
async function appendThrowCatchNestedLoopRecovery(outerModes, modes, retry) {
  const page = await read({ limit: 25 });
  page.rows = page.rows.slice(0, 24);
  for (const outerMode of outerModes) {
    try {
      for (const mode of modes) {
        try {
          if (mode === "preview") {
            page.rows.push({ summary: true });
            throw new Error("preview");
          }
          return { hasNext: page.rows.length === 25 };
        } catch (error) {
          if (retry) throw error;
        }
        return { hasNext: false };
      }
    } catch {}
  }
}
async function appendThrowCatchNestedLoopFallbackReturn(outerModes, modes, retry) {
  const page = await read({ limit: 25 });
  page.rows = page.rows.slice(0, 24);
  for (const outerMode of outerModes) {
    try {
      for (const mode of modes) {
        try {
          if (mode === "preview") {
            page.rows.push({ summary: true });
            throw new Error("preview");
          }
          return { hasNext: page.rows.length === 25 };
        } catch (error) {
          if (retry) throw error;
        }
        return { hasNext: false };
      }
    } catch {}
    return { hasNext: false };
  }
}
async function appendThrowInnerLoopRepeatBeforeOuterReturn(outerModes, modes) {
  const page = await read({ limit: 25 });
  page.rows = page.rows.slice(0, 24);
  for (const outerMode of outerModes) {
    try {
      for (const mode of modes) {
        try {
          if (mode === "preview") {
            page.rows.push({ summary: true });
            throw new Error("preview");
          }
          return { hasNext: page.rows.length === 25 };
        } catch {}
      }
      return { hasNext: false };
    } catch {}
  }
}
async function appendThrowNestedUnbracedLoopFallbackReturn(groups) {
  const page = await read({ limit: 25 });
  page.rows = page.rows.slice(0, 24);
  for (const group of groups)
    for (const mode of group) {
      try {
        if (mode === "preview") {
          page.rows.push({ summary: true });
          throw new Error("preview");
        }
        return { hasNext: page.rows.length === 25 };
      } catch {}
      return { hasNext: false };
    }
}
async function appendThrowCatchMiddleLoopRecovery(batches, retry) {
  const page = await read({ limit: 25 });
  page.rows = page.rows.slice(0, 24);
  for (const batch of batches)
    if (batch) {
      for (const group of batch) {
        try {
          for (const mode of group) {
            try {
              if (mode === "preview") {
                page.rows.push({ summary: true });
                throw new Error("preview");
              }
              return { hasNext: page.rows.length === 25 };
            } catch (error) {
              if (retry) throw error;
            }
            return { hasNext: false };
          }
        } catch {}
      }
      return { hasNext: false };
    }
}
async function appendThrowCatchMiddleLoopFallbackReturn(batches, retry) {
  const page = await read({ limit: 25 });
  page.rows = page.rows.slice(0, 24);
  for (const batch of batches)
    if (batch) {
      for (const group of batch) {
        try {
          for (const mode of group) {
            try {
              if (mode === "preview") {
                page.rows.push({ summary: true });
                throw new Error("preview");
              }
              return { hasNext: page.rows.length === 25 };
            } catch (error) {
              if (retry) throw error;
            }
            return { hasNext: false };
          }
        } catch {}
        return { hasNext: false };
      }
      return { hasNext: false };
    }
}
async function appendThrowFinallyCleanupOuterRecovery(groups) {
  const page = await read({ limit: 25 });
  page.rows = page.rows.slice(0, 24);
  for (const group of groups)
    try {
      for (const mode of group) {
        try {
          if (mode === "preview") {
            page.rows.push({ summary: true });
            throw new Error("preview");
          }
          return { hasNext: page.rows.length === 25 };
        } catch {
        } finally {
          if (mode === "preview") JSON.parse(mode);
        }
        return { hasNext: false };
      }
    } catch {}
}
async function appendThrowFinallyCleanupWithoutRecovery(modes) {
  const page = await read({ limit: 25 });
  page.rows = page.rows.slice(0, 24);
  for (const mode of modes) {
    try {
      if (mode === "preview") {
        page.rows.push({ summary: true });
        throw new Error("preview");
      }
      return { hasNext: page.rows.length === 25 };
    } catch {
    } finally {
      if (mode === "preview") JSON.parse(mode);
    }
    return { hasNext: false };
  }
}
async function appendThrowFinallyCleanupLocalCatch(groups) {
  const page = await read({ limit: 25 });
  page.rows = page.rows.slice(0, 24);
  for (const group of groups)
    try {
      for (const mode of group) {
        try {
          if (mode === "preview") {
            page.rows.push({ summary: true });
            throw new Error("preview");
          }
          return { hasNext: page.rows.length === 25 };
        } catch {
        } finally {
          try {
            if (mode === "preview") JSON.parse(mode);
          } catch {}
        }
        return { hasNext: false };
      }
    } catch {}
}
async function appendThrowAwaitFallbackLocalCatch(groups) {
  const page = await read({ limit: 25 });
  page.rows = page.rows.slice(0, 24);
  for (const group of groups)
    try {
      for (const mode of group) {
        try {
          if (mode === "preview") {
            page.rows.push({ summary: true });
            throw new Error("preview");
          }
          return { hasNext: page.rows.length === 25 };
        } catch {}
        try {
          return await recover();
        } catch {
          return { hasNext: false };
        }
      }
    } catch {}
}
async function appendThrowAwaitCatchFallthrough(groups) {
  const page = await read({ limit: 25 });
  page.rows = page.rows.slice(0, 24);
  for (const group of groups)
    try {
      for (const mode of group) {
        try {
          if (mode === "preview") {
            page.rows.push({ summary: true });
            throw new Error("preview");
          }
          return { hasNext: page.rows.length === 25 };
        } catch {}
        try {
          return await recover();
        } catch {}
      }
    } catch {}
}
async function appendThrowHandlerCatchFallthrough(modes) {
  const page = await read({ limit: 25 });
  page.rows = page.rows.slice(0, 24);
  for (const mode of modes) {
    try {
      if (mode === "preview") {
        page.rows.push({ summary: true });
        throw new Error("preview");
      }
      return { hasNext: page.rows.length === 25 };
    } catch {
      try {
        return await recover();
      } catch {}
    }
  }
}
async function appendThrowIntermediateFinallyOuterRecovery(groups) {
  const page = await read({ limit: 25 });
  page.rows = page.rows.slice(0, 24);
  for (const group of groups) {
    try {
      try {
        for (const mode of group) {
          try {
            if (mode === "preview") {
              page.rows.push({ summary: true });
              throw new Error("preview");
            }
            return { hasNext: page.rows.length === 25 };
          } catch {}
          return { hasNext: false };
        }
      } finally {
        JSON.parse("cleanup");
      }
    } catch {}
  }
}
async function appendThrowIntermediateFinallyWithoutRecovery(groups) {
  const page = await read({ limit: 25 });
  page.rows = page.rows.slice(0, 24);
  for (const group of groups) {
    try {
      for (const mode of group) {
        try {
          if (mode === "preview") {
            page.rows.push({ summary: true });
            throw new Error("preview");
          }
          return { hasNext: page.rows.length === 25 };
        } catch {}
        return { hasNext: false };
      }
    } finally {
      JSON.parse("cleanup");
    }
  }
}
async function appendThrowFinallyCleanupMaskedReturn(groups) {
  const page = await read({ limit: 25 });
  page.rows = page.rows.slice(0, 24);
  for (const group of groups)
    try {
      for (const mode of group) {
        try {
          if (mode === "preview") {
            page.rows.push({ summary: true });
            throw new Error("preview");
          }
          return { hasNext: page.rows.length === 25 };
        } catch {
        } finally {
          try {
            JSON.parse(mode);
          } finally {
            return { hasNext: false };
          }
        }
        return { hasNext: false };
      }
    } catch {}
}
async function appendThrowFinallyCleanupPartiallyMasked(groups) {
  const page = await read({ limit: 25 });
  page.rows = page.rows.slice(0, 24);
  for (const group of groups)
    try {
      for (const mode of group) {
        try {
          if (mode === "preview") {
            page.rows.push({ summary: true });
            throw new Error("preview");
          }
          return { hasNext: page.rows.length === 25 };
        } catch {
        } finally {
          try {
            JSON.parse(mode);
          } finally {
            try {
              return await cleanup();
            } catch {}
          }
        }
        return { hasNext: false };
      }
    } catch {}
}
async function appendThrowFinallyCleanupRethrowingCatch(groups) {
  const page = await read({ limit: 25 });
  page.rows = page.rows.slice(0, 24);
  for (const group of groups)
    try {
      for (const mode of group) {
        try {
          if (mode === "preview") {
            page.rows.push({ summary: true });
            throw new Error("preview");
          }
          return { hasNext: page.rows.length === 25 };
        } catch {
        } finally {
          try {
            JSON.parse(mode);
          } catch {
            JSON.parse("recovery");
          }
        }
        return { hasNext: false };
      }
    } catch {}
}
async function appendThrowFinallyCleanupUnreachableCatch(groups) {
  const page = await read({ limit: 25 });
  page.rows = page.rows.slice(0, 24);
  for (const group of groups)
    try {
      for (const mode of group) {
        try {
          if (mode === "preview") {
            page.rows.push({ summary: true });
            throw new Error("preview");
          }
          return { hasNext: page.rows.length === 25 };
        } catch {
        } finally {
          try {
            mode;
          } catch {
            JSON.parse(mode);
          }
        }
        return { hasNext: false };
      }
    } catch {}
}
async function appendThrowFinallyCleanupMaskedLoop(groups) {
  const page = await read({ limit: 25 });
  page.rows = page.rows.slice(0, 24);
  for (const group of groups)
    try {
      for (const mode of group) {
        try {
          if (mode === "preview") {
            page.rows.push({ summary: true });
            throw new Error("preview");
          }
          return { hasNext: page.rows.length === 25 };
        } catch {
        } finally {
          try {
            JSON.parse(mode);
          } finally {
            while (true) return { hasNext: false };
          }
        }
        return { hasNext: false };
      }
    } catch {}
}
async function appendThrowingReturnExpressionCatch() {
  const page = await read({ limit: 25 });
  page.rows = page.rows.slice(0, 24);
  try {
    page.rows.push({ summary: true });
    return recover();
  } catch {}
  return { hasNext: page.rows.length === 25 };
}
async function appendPlainReturnCatch() {
  const page = await read({ limit: 25 });
  page.rows = page.rows.slice(0, 24);
  try {
    page.rows.push({ summary: true });
    return { hasNext: false };
  } catch {}
  return { hasNext: page.rows.length === 25 };
}
async function appendThrowingReturnExpressionCatchReturns() {
  const page = await read({ limit: 25 });
  page.rows = page.rows.slice(0, 24);
  try {
    page.rows.push({ summary: true });
    return recover();
  } catch {
    return { hasNext: false };
  }
  return { hasNext: page.rows.length === 25 };
}
async function appendThrowingReturnExpressionFallback(preview) {
  const page = await read({ limit: 25 });
  page.rows = page.rows.slice(0, 24);
  if (preview) {
    try {
      page.rows.push({ summary: true });
      return recover();
    } catch {}
    return { hasNext: false };
  }
  return { hasNext: page.rows.length === 25 };
}
async function appendThrowingReturnExpressionRecoveredFallback(preview) {
  const page = await read({ limit: 25 });
  page.rows = page.rows.slice(0, 24);
  try {
    if (preview) {
      try {
        page.rows.push({ summary: true });
        return recover();
      } catch {}
      return recoverFallback();
    }
  } catch {}
  return { hasNext: page.rows.length === 25 };
}
async function appendThrowingReturnExpressionPlainFallbackOuterCatch(preview) {
  const page = await read({ limit: 25 });
  page.rows = page.rows.slice(0, 24);
  try {
    if (preview) {
      try {
        page.rows.push({ summary: true });
        return recover();
      } catch {}
      return { hasNext: false };
    }
  } catch {}
  return { hasNext: page.rows.length === 25 };
}
async function appendThrowPlainFallback(preview) {
  const page = await read({ limit: 25 });
  page.rows = page.rows.slice(0, 24);
  if (preview) {
    try {
      page.rows.push({ summary: true });
      throw new Error("preview");
    } catch {}
    return { hasNext: false };
  }
  return { hasNext: page.rows.length === 25 };
}
async function appendFinalizerCaughtThrowPendingBreak() {
  const page = await read({ limit: 25 });
  page.rows = page.rows.slice(0, 24);
  switch (page.mode) {
    case "preview":
      try {
        break;
      } finally {
        try {
          page.rows.push({ summary: true });
          throw new Error("preview");
        } catch {}
      }
      return { hasNext: false };
  }
  return { hasNext: page.rows.length === 25 };
}
async function appendFinalizerCaughtThrowPendingThrow() {
  const page = await read({ limit: 25 });
  page.rows = page.rows.slice(0, 24);
  try {
    try {
      throw new Error("pending");
    } finally {
      try {
        page.rows.push({ summary: true });
        throw new Error("preview");
      } catch {}
    }
    return { hasNext: false };
  } catch {}
  return { hasNext: page.rows.length === 25 };
}
async function appendFinalizerCaughtThrowPlainFallback(preview) {
  const page = await read({ limit: 25 });
  page.rows = page.rows.slice(0, 24);
  if (preview) {
    try {
      void preview;
    } finally {
      try {
        page.rows.push({ summary: true });
        throw new Error("preview");
      } catch {}
    }
    return { hasNext: false };
  }
  return { hasNext: page.rows.length === 25 };
}
async function appendThrowingReturnTaggedFallback(preview) {
  const page = await read({ limit: 25 });
  page.rows = page.rows.slice(0, 24);
  try {
    if (preview) {
      try {
        page.rows.push({ summary: true });
        return recover();
      } catch {}
      return renderFallback`preview`;
    }
  } catch {}
  return { hasNext: page.rows.length === 25 };
}
async function* appendThrowingReturnYieldFallback(preview) {
  const page = await read({ limit: 25 });
  page.rows = page.rows.slice(0, 24);
  try {
    if (preview) {
      try {
        page.rows.push({ summary: true });
        return recover();
      } catch {}
      return yield renderFallback;
    }
  } catch {}
  return { hasNext: page.rows.length === 25 };
}
async function appendFinalizerCaughtThrowHandledPending(preview) {
  const page = await read({ limit: 25 });
  page.rows = page.rows.slice(0, 24);
  if (preview) {
    try {
      throw new Error("pending");
    } catch {
    } finally {
      try {
        page.rows.push({ summary: true });
        throw new Error("preview");
      } catch {}
    }
    return { hasNext: false };
  }
  return { hasNext: page.rows.length === 25 };
}
async function appendFinalizerCaughtThrowUncaughtPending(preview) {
  const page = await read({ limit: 25 });
  page.rows = page.rows.slice(0, 24);
  if (preview) {
    try {
      throw new Error("pending");
    } finally {
      try {
        page.rows.push({ summary: true });
        throw new Error("preview");
      } catch {}
    }
    return { hasNext: false };
  }
  return { hasNext: page.rows.length === 25 };
}
async function appendFinalizerCaughtThrowRecoveredPendingReturn(preview) {
  const page = await read({ limit: 25 });
  page.rows = page.rows.slice(0, 24);
  try {
    if (preview) {
      try {
        throw new Error("pending");
      } finally {
        try {
          page.rows.push({ summary: true });
          throw new Error("preview");
        } catch {}
      }
      return { hasNext: false };
    }
  } catch {
    return { hasNext: false };
  }
  return { hasNext: page.rows.length === 25 };
}
async function appendFinalizerCaughtThrowLocalBreak(preview) {
  const page = await read({ limit: 25 });
  page.rows = page.rows.slice(0, 24);
  if (preview) {
    try {
      switch (page.mode) {
        case "cached":
          break;
      }
    } finally {
      try {
        page.rows.push({ summary: true });
        throw new Error("preview");
      } catch {}
    }
    return { hasNext: false };
  }
  return { hasNext: page.rows.length === 25 };
}
async function appendFinalizerCaughtThrowPendingLabeledBreak() {
  const page = await read({ limit: 25 });
  page.rows = page.rows.slice(0, 24);
  outer: switch (page.mode) {
    case "preview":
      try {
        break outer;
      } finally {
        try {
          page.rows.push({ summary: true });
          throw new Error("preview");
        } catch {}
      }
      return { hasNext: false };
  }
  return { hasNext: page.rows.length === 25 };
}
async function appendFinalizerCaughtThrowLocalLabeledBreak(preview) {
  const page = await read({ limit: 25 });
  page.rows = page.rows.slice(0, 24);
  if (preview) {
    try {
      outer: switch (page.mode) {
        case "cached":
          break outer;
      }
    } finally {
      try {
        page.rows.push({ summary: true });
        throw new Error("preview");
      } catch {}
    }
    return { hasNext: false };
  }
  return { hasNext: page.rows.length === 25 };
}
async function appendFinalizerCleanupCall() {
  const page = await read({ limit: 25 });
  page.rows = page.rows.slice(0, 24);
  try {
    try {
      page.rows.push({ summary: true });
      return { hasNext: false };
    } finally {
      cleanup();
    }
  } catch {}
  return { hasNext: page.rows.length === 25 };
}
async function appendFinalizerNormalCompletion() {
  const page = await read({ limit: 25 });
  page.rows = page.rows.slice(0, 24);
  try {
    try {
      page.rows.push({ summary: true });
      return { hasNext: false };
    } finally {
      0;
    }
  } catch {}
  return { hasNext: page.rows.length === 25 };
}
async function appendPropertyAccessReturn() {
  const page = await read({ limit: 25 });
  page.rows = page.rows.slice(0, 24);
  try {
    page.rows.push({ summary: true });
    return result.value;
  } catch {}
  return { hasNext: page.rows.length === 25 };
}
async function appendMutationStatementThrows() {
  const page = await read({ limit: 25 });
  page.rows = page.rows.slice(0, 24);
  try {
    (page.rows.push({ summary: true }), fail());
    return { hasNext: false };
  } catch {}
  return { hasNext: page.rows.length === 25 };
}
async function appendRecoveringHandlerReturnThrows() {
  const page = await read({ limit: 25 });
  page.rows = page.rows.slice(0, 24);
  try {
    try {
      page.rows.push({ summary: true });
      throw failure;
    } catch {
      return recover();
    }
  } catch {}
  return { hasNext: page.rows.length === 25 };
}
async function appendPreMutationConditionThrows() {
  const page = await read({ limit: 25 });
  page.rows = page.rows.slice(0, 24);
  try {
    if (isPreview()) page.rows.push({ summary: true });
    return { hasNext: false };
  } catch {}
  return { hasNext: page.rows.length === 25 };
}
async function appendSafeFallbackRead() {
  const fallback = { rows: [] };
  const page = await read({ limit: 25 });
  page.rows = page.rows.slice(0, 24);
  try {
    page.rows.push({ summary: true });
    return { rows: fallback.rows, hasNext: false };
  } catch {}
  return { hasNext: page.rows.length === 25 };
}
async function appendEscapedFallbackRead() {
  const fallback = { rows: [] };
  inspect(fallback);
  const page = await read({ limit: 25 });
  page.rows = page.rows.slice(0, 24);
  try {
    page.rows.push({ summary: true });
    return { rows: fallback.rows, hasNext: false };
  } catch {}
  return { hasNext: page.rows.length === 25 };
}
async function appendFinalizerCatchBindingFailure() {
  const page = await read({ limit: 25 });
  page.rows = page.rows.slice(0, 24);
  try {
    try {
      page.rows.push({ summary: true });
      return { hasNext: false };
    } finally {
      try {
        throw failure;
      } catch ({ message }) {
        void message;
      }
    }
  } catch {}
  return { hasNext: page.rows.length === 25 };
}
async function appendFinalizerCatchIdentifierBinding() {
  const page = await read({ limit: 25 });
  page.rows = page.rows.slice(0, 24);
  try {
    try {
      page.rows.push({ summary: true });
      return { hasNext: false };
    } finally {
      try {
        throw failure;
      } catch (error) {
        void error;
      }
    }
  } catch {}
  return { hasNext: page.rows.length === 25 };
}
async function appendOuterCallThrows() {
  const page = await read({ limit: 25 });
  page.rows = page.rows.slice(0, 24);
  try {
    consume(page.rows.push({ summary: true }));
    return { hasNext: false };
  } catch {}
  return { hasNext: page.rows.length === 25 };
}
async function appendRecoveringHandlerSafeFallbackRead() {
  const fallback = { rows: [] };
  const page = await read({ limit: 25 });
  page.rows = page.rows.slice(0, 24);
  try {
    try {
      page.rows.push({ summary: true });
      throw failure;
    } catch {
      return fallback.rows;
    }
  } catch {}
  return { hasNext: page.rows.length === 25 };
}
async function appendIfTestThrowsAfterMutation() {
  const page = await read({ limit: 25 });
  page.rows = page.rows.slice(0, 24);
  try {
    if ((page.rows.push({ summary: true }), isPreview())) {
      consume(true);
    }
    return { hasNext: false };
  } catch {}
  return { hasNext: page.rows.length === 25 };
}
async function appendIfSameBranchThrows(preview) {
  const page = await read({ limit: 25 });
  page.rows = page.rows.slice(0, 24);
  try {
    if (preview) (page.rows.push({ summary: true }), fail());
    return { hasNext: false };
  } catch {}
  return { hasNext: page.rows.length === 25 };
}
async function appendIfAlternateDoesNotThrowAfterMutation(preview) {
  const page = await read({ limit: 25 });
  page.rows = page.rows.slice(0, 24);
  try {
    if (preview) page.rows.push({ summary: true });
    else fail();
    return { hasNext: false };
  } catch {}
  return { hasNext: page.rows.length === 25 };
}
async function appendConditionalSameBranchThrows(preview) {
  const page = await read({ limit: 25 });
  page.rows = page.rows.slice(0, 24);
  try {
    preview ? (page.rows.push({ summary: true }), fail()) : 0;
    return { hasNext: false };
  } catch {}
  return { hasNext: page.rows.length === 25 };
}
async function appendConditionalAlternateDoesNotThrow(preview) {
  const page = await read({ limit: 25 });
  page.rows = page.rows.slice(0, 24);
  try {
    preview ? page.rows.push({ summary: true }) : fail();
    return { hasNext: false };
  } catch {}
  return { hasNext: page.rows.length === 25 };
}
async function appendDirectFallbackRead() {
  const page = await read({ limit: 25 });
  page.rows = page.rows.slice(0, 24);
  try {
    page.rows.push({ summary: true });
    return { rows: { rows: [] }.rows, hasNext: false };
  } catch {}
  return { hasNext: page.rows.length === 25 };
}
async function appendGetterFallbackRead() {
  const fallback = {
    rows: [],
    get rows() {
      throw failure;
    },
  };
  const page = await read({ limit: 25 });
  page.rows = page.rows.slice(0, 24);
  try {
    page.rows.push({ summary: true });
    return { rows: fallback.rows, hasNext: false };
  } catch {}
  return { hasNext: page.rows.length === 25 };
}
async function appendMethodReceiverMutatesFallback() {
  const fallback = {
    rows: [],
    define() {
      Object.defineProperty(this, "rows", {
        get() {
          throw failure;
        },
      });
    },
  };
  fallback.define();
  const page = await read({ limit: 25 });
  page.rows = page.rows.slice(0, 24);
  try {
    page.rows.push({ summary: true });
    return { rows: fallback.rows, hasNext: false };
  } catch {}
  return { hasNext: page.rows.length === 25 };
}
async function appendFinalizerArrayCatchBindingFailure() {
  const page = await read({ limit: 25 });
  page.rows = page.rows.slice(0, 24);
  try {
    try {
      page.rows.push({ summary: true });
      return { hasNext: false };
    } finally {
      try {
        throw failure;
      } catch ([message]) {
        void message;
      }
    }
  } catch {}
  return { hasNext: page.rows.length === 25 };
}
async function appendLoopBoundFallbackReceiver(items) {
  const page = await read({ limit: 25 });
  page.rows = page.rows.slice(0, 24);
  try {
    for (const item of items) {
      page.rows.push(item);
      return item.rows;
    }
    return { hasNext: false };
  } catch {}
  return { hasNext: page.rows.length === 25 };
}
async function appendAssignmentWriteFailure(target, extra) {
  const page = await read({ limit: 25 });
  page.rows = page.rows.slice(0, 24);
  try {
    target.count = page.rows.push(extra);
    return { hasNext: false };
  } catch {}
  return { hasNext: page.rows.length === 25 };
}
async function appendIdentifierAssignmentDoesNotWriteObject(extra) {
  let count = 0;
  const page = await read({ limit: 25 });
  page.rows = page.rows.slice(0, 24);
  try {
    count = page.rows.push(extra);
    return { hasNext: false };
  } catch {}
  consume(count);
  return { hasNext: page.rows.length === 25 };
}
async function appendConditionalIteratorFailure(preview, extras) {
  const page = await read({ limit: 25 });
  page.rows = page.rows.slice(0, 24);
  try {
    if (preview) for (const item of extras()) page.rows.push(item);
    return { hasNext: false };
  } catch {}
  return { hasNext: page.rows.length === 25 };
}
async function appendFallbackSpreadFailure() {
  const fallback = { rows: cachedRows };
  const page = await read({ limit: 25 });
  page.rows = page.rows.slice(0, 24);
  try {
    page.rows.push({ summary: true });
    return { rows: [...fallback.rows], hasNext: false };
  } catch {}
  return { hasNext: page.rows.length === 25 };
}
async function appendSkippedSwitchInitialization(kind) {
  const page = await read({ limit: 25 });
  page.rows = page.rows.slice(0, 24);
  switch (kind) {
    case "cached":
      const fallback = { rows: [] };
      consume(fallback.rows);
      break;
    case "preview":
      try {
        page.rows.push({ summary: true });
        return { rows: fallback.rows, hasNext: false };
      } catch {}
      break;
  }
  return { hasNext: page.rows.length === 25 };
}
async function appendSameCaseInitialization(kind) {
  const page = await read({ limit: 25 });
  page.rows = page.rows.slice(0, 24);
  switch (kind) {
    case "preview":
      const fallback = { rows: [] };
      try {
        page.rows.push({ summary: true });
        return { rows: fallback.rows, hasNext: false };
      } catch {}
      break;
  }
  return { hasNext: page.rows.length === 25 };
}
async function appendArrayDestructuringFailure(extra) {
  const page = await read({ limit: 25 });
  page.rows = page.rows.slice(0, 24);
  try {
    const [count] = page.rows.push(extra);
    consume(count);
    return { hasNext: false };
  } catch {}
  return { hasNext: page.rows.length === 25 };
}
async function appendConstAssignmentFailure(extra) {
  const count = 0;
  const page = await read({ limit: 25 });
  page.rows = page.rows.slice(0, 24);
  try {
    count = page.rows.push(extra);
    return { hasNext: false };
  } catch {}
  consume(count);
  return { hasNext: page.rows.length === 25 };
}
async function appendParameterAssignmentDoesNotWriteObject(count, extra) {
  const page = await read({ limit: 25 });
  page.rows = page.rows.slice(0, 24);
  try {
    count = page.rows.push(extra);
    return { hasNext: false };
  } catch {}
  consume(count);
  return { hasNext: page.rows.length === 25 };
}
const sharedFallback = { rows: [] };
const appendSharedArrowFallback = async () => {
  const page = await read({ limit: 25 });
  page.rows = page.rows.slice(0, 24);
  try {
    page.rows.push({ summary: true });
    return { rows: sharedFallback.rows, hasNext: false };
  } catch {}
  return { hasNext: page.rows.length === 25 };
};
consume(appendSharedArrowFallback);
const hoistedSharedFallback = { rows: [] };
function appendSharedHoistedFallback() {
  const page = read({ limit: 25 });
  page.rows = page.rows.slice(0, 24);
  try {
    page.rows.push({ summary: true });
    return { rows: hoistedSharedFallback.rows, hasNext: false };
  } catch {}
  return { hasNext: page.rows.length === 25 };
}
consume(appendSharedHoistedFallback);
