// The operator's view of the bit pool: how many steps of slots it has grown, whether a
// slot under the ceiling is still free, and whether it has stopped.
// BITS = 2 and LIMIT = 6, so one step is 4 slots and the pool stops at 6.

const BITS = 2;
const STEP = BITS * BITS;
const LIMIT = 6;

const words = (v) =>
  Object.keys(v.occ)
    .map(Number)
    .sort((a, b) => a - b)
    .map((k) => v.occ[k]);

const capacity = (v) => words(v).length * BITS;

// Slots the pool may hand out and has not taken: a free slot below the ceiling.
const freeUnderCeiling = (v) => {
  const ws = words(v);
  let free = 0;

  for (let i = 0; i < Math.min(capacity(v), LIMIT); i += 1) {
    const word = ws[Math.floor(i / BITS)] || [];

    if (!word.includes(i % BITS)) {
      free += 1;
    }
  }

  return free;
};

const describe = (v) => {
  if (v.refused) {
    return "Refused: the ceiling leaves no slot";
  }

  if (v.used === 0) {
    return "No slot taken";
  }

  const steps = capacity(v) / STEP;
  const room = freeUnderCeiling(v) > 0;

  if (steps === 1) {
    return room ? "One step of slots, room under the ceiling" : "One step of slots, every slot taken";
  }

  return room ? "Two steps of slots, room under the ceiling" : "Two steps of slots, the ceiling is reached";
};

const LAST_SLOT = [
  "One step of slots, every slot taken",
  "Two steps of slots, the ceiling is reached",
];

export const title = "Asking the bit pool for a slot";

export const state = describe;

export const group = (v) => {
  if (v.refused) {
    return "Stopped";
  }

  if (v.used === 0) {
    return "Taking slots";
  }

  return freeUnderCeiling(v) > 0 ? "Taking slots" : "No room under the ceiling";
};

export const colors = {
  "Taking slots": "teal",
  "No room under the ceiling": "orange",
  Stopped: "pink",
};

// The pool is cleared from every state, which is one universal reset rather than a
// shape of the pool, so the chart leaves it out.
export const step = (action, from, to) => {
  switch (action) {
    case "AllocateTheLowestFreeSlot":
      return LAST_SLOT.includes(describe(to))
        ? "you ask for a slot [the last one under the ceiling]"
        : "you ask for a slot, and the lowest free one is taken";
    case "AllocateByAddingAStep":
      return from.used === 0
        ? "you ask for a slot, and the lowest free one is taken"
        : "you ask for a slot [every slot taken], so a step of slots is added";
    case "ThePoolRefusesPastTheCeiling":
      return "you ask for a slot [the ceiling leaves no room], so the pool stops";
    case "ASlotIsFreed":
      return "you free a slot";
    case "ThePoolIsCleared":
      return null;
    case "Done":
      return "nothing more happens";
    default:
      return undefined;
  }
};
