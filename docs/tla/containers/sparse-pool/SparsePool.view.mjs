// The operator's view of the sparse pool: whether a slot holds a value, whether a
// hole sits between the values, and whether the last insert was refused. A refusal
// keeps the pool usable, so a refused state is not a stopped state.

const LIMIT = 2;

const occupied = (v) => (v.occ || []).length;

const describe = (v) => {
  const suffix = v.refused ? " [the pool refused and kept its state]" : "";

  if (v.draining) {
    return occupied(v) === 0 ? "A drain holds only holes" : "A drain is taking the values";
  }

  const held = occupied(v);

  if (held === 0) {
    return "No slot taken" + suffix;
  }

  if (held === LIMIT) {
    return "Every slot taken" + suffix;
  }

  return "Values held with holes" + suffix;
};

export const title = "Filling a sparse pool";

export const state = describe;

export const group = (v) => {
  if (v.refused) {
    return "Refused, still usable";
  }

  return v.draining ? "Draining" : "Holding values";
};

export const colors = {
  "Holding values": "teal",
  Draining: "purple",
  "Refused, still usable": "pink",
};

const plain = (v) => describe(v).replace(/ \[.*\]$/, "");

export const step = (action, from, to) => {
  switch (action) {
    case "AnInsertTakesTheLowestFreeSlot":
      return plain(to) === "Every slot taken"
        ? "you insert a value [that was the last free slot]"
        : "you insert a value";
    case "AnInsertRefusesPastTheCeiling":
      return "you insert a value [every slot under the ceiling is taken], the pool returns Err and keeps its state";
    case "AValueIsTakenOutAndTheSlotIsHollowed":
      return plain(to) === "No slot taken"
        ? "the pool is emptied, and every slot is freed"
        : "you take a value out, and a hole is left";
    case "AValueIsReplacedInPlace":
      return "you put a value in place of another";
    case "ThePoolIsCleared":
      if (plain(from) === "No slot taken") {
        return null;
      }

      return plain(to) === "No slot taken"
        ? "the pool is emptied, and every slot is freed"
        : "you drop every value, and every slot is freed";
    case "YouAskForADrain":
      return plain(to) === "A drain holds only holes"
        ? "you ask for every value at once [the pool holds nothing]"
        : "you ask for every value at once";
    case "TheDrainSkipsAHole":
      return "a hole is passed over";
    case "TheDrainYieldsTheNextValue":
      return plain(to) === "A drain holds only holes"
        ? "the last value is handed to you, and only holes are left"
        : "a value is handed to you";
    case "TheDrainStops":
    case "TheDrainIsDropped":
      return "the drain ends, and the pool is empty";
    default:
      return undefined;
  }
};
