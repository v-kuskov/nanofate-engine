// The operator's view of the sparse pool: whether a slot holds a value, whether a
// hole sits between the values, and whether the pool has stopped.
// SLOTS = 0..1 and LIMIT = 2, so the pool holds two values at most.

const LIMIT = 2;

const occupied = (v) => (v.occ || []).length;

const describe = (v) => {
  if (v.refused) {
    return "Stopped: no slot is free";
  }

  if (v.draining) {
    return occupied(v) === 0 ? "A drain holds only holes" : "A drain is taking the values";
  }

  const held = occupied(v);

  if (held === 0) {
    return "No slot taken";
  }

  if (held === LIMIT) {
    return "Every slot taken";
  }

  return "Values held with holes";
};

export const title = "Filling a sparse pool";

export const state = describe;

export const group = (v) => {
  if (v.refused) {
    return "Stopped";
  }

  return v.draining ? "Draining" : "Holding values";
};

export const colors = {
  "Holding values": "teal",
  Draining: "purple",
  Stopped: "pink",
};

export const step = (action, from, to) => {
  switch (action) {
    case "AnInsertTakesTheLowestFreeSlot":
      return describe(to) === "Every slot taken"
        ? "you insert a value [that was the last free slot]"
        : "you insert a value";
    case "AnInsertRefusesPastTheCeiling":
      return "you insert a value [every slot is taken], so the pool stops";
    case "AValueIsTakenOutAndTheSlotIsHollowed":
      return describe(to) === "No slot taken"
        ? "the pool is emptied, and every slot is freed"
        : "you take a value out, and a hole is left";
    case "AValueIsReplacedInPlace":
      return "you put a value in place of another";
    case "ThePoolIsCleared":
      if (describe(from) === "No slot taken") {
        return null;
      }

      return describe(to) === "No slot taken"
        ? "the pool is emptied, and every slot is freed"
        : "you drop every value, and every slot is freed";
    case "YouAskForADrain":
      return describe(to) === "A drain holds only holes"
        ? "you ask for every value at once [the pool holds nothing]"
        : "you ask for every value at once";
    case "TheDrainSkipsAHole":
      return "a hole is passed over";
    case "TheDrainYieldsTheNextValue":
      return describe(to) === "A drain holds only holes"
        ? "the last value is handed to you, and only holes are left"
        : "a value is handed to you";
    case "TheDrainStops":
    case "TheDrainIsDropped":
      return "the drain ends, and the pool is empty";
    case "Done":
      return "nothing more happens";
    default:
      return undefined;
  }
};
