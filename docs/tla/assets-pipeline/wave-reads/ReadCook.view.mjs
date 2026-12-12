export const title = "One cook, keyed by the files each member read";

const settled = (v) => Object.values(v.how).filter((h) => h !== "none").length;

export const state = (v) => {
  if (v.phase === "cooking") return `Cooking [${settled(v)} of 2 members settled]`;
  if (v.phase === "cooked") return "Cooked";
  return "Ready";
};

export const group = (v) => {
  if (v.phase === "cooking") return "Cooking";
  if (v.phase === "cooked") return "Cooked";
  return "Idle";
};

export const colors = { Idle: "blue", Cooking: "orange", Cooked: "teal" };

export const step = (action, from, to) => {
  switch (action) {
    case "Start": return "you start a cook";
    case "Pack":
    case "Keep": return "a member settles [packed or kept]";
    case "Finish": return "the cook finishes";
    case "Done": return "you come back later";
    case "Edit": return "you edit a file";
    default: return null;
  }
};
