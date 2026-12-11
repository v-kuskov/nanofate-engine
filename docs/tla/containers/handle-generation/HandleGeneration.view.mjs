// The operator's view of a handle: how many slots the pool addresses, how many of
// them hold a value, and whether a slot's generation has come round to a value it
// carried before. INDEX_BITS = 1 and GEN_BITS = 2, so the pool addresses two slots
// at most, and a slot comes round after three frees.

const CYCLE = 3;

const capacity = (v) => Object.keys(v.gen || {}).length;

const live = (v) => {
  const occ = v.occ;
  return Array.isArray(occ) ? occ.length : Object.keys(occ || {}).length;
};

const cameRound = (v) => {
  const frees = v.frees || {};
  return Object.keys(frees).some((k) => frees[k] >= CYCLE);
};

const describe = (v) => {
  const base =
    capacity(v) === 0
      ? "No slot to name"
      : live(v) === 0
        ? "Every addressable slot is free"
        : live(v) === 1
          ? "One slot holds a value"
          : "Both slots hold a value";

  return cameRound(v) ? base + " [a slot came round]" : base;
};

export const title = "What a handle names";

export const state = describe;

export const group = (v) =>
  cameRound(v) ? "The generations came round" : "Before the wrap";

export const colors = {
  "Before the wrap": "teal",
  "The generations came round": "pink",
};

export const step = (action, from, to) => {
  switch (action) {
    case "ASlotIsMinted":
      return "you put a value in, and the pool takes a free slot";
    case "ASlotIsTakenInANewSlot":
      return "you put a value in [every addressable slot holds one], so the pool addresses one more slot";
    case "ASlotIsFreed":
      return cameRound(to) && !cameRound(from)
        ? "you take the value out, and the slot's generation comes round"
        : "you take the value out, and the slot's generation goes one on";
    case "ThePoolIsCleared":
      return "you take every value out at once, and each slot that held one goes one on";
    default:
      return undefined;
  }
};
