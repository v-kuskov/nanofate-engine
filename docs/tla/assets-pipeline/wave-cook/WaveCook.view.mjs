export const title = "One Debug cook of one Bundle, in waves";

export const state = (v) => {
  if (v.phase === "cooking") {
    if (v.wave.length > 0) return `Cooking [wave ${v.waves}]`;
    if (v.next.length > 0) return `Cooking [wave ${v.waves} settled]`;
    return `Cooking [wave ${v.waves}, the last]`;
  }
  if (v.phase === "cooked") {
    return v.failed.length > 0 ? "Cooked [a member kept its old file]" : "Cooked";
  }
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
    case "NextWave": return "the next wave starts";
    case "Sweep": return "the cook removes the files that no member holds";
    case "Done": return "you come back later";
    case "Edit": return "you edit a source file";
    case "Replan": return "a root asset leaves the config";
    // One member of the wave settles, whichever way it settles.
    case "Pack":
    case "Keep":
    case "Fail": return "a member settles";
    default: return null;
  }
};
