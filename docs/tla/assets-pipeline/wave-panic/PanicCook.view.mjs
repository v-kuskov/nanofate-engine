export const title = "One cook when a task panics";

export const state = (v) => {
  if (v.phase === "cooking") {
    return v.wave.length > 0 ? "Cooking [tasks still running]" : "Cooking [every task settled]";
  }
  if (v.phase === "cooked") return "Cooked";
  if (v.phase === "failed") return "Failed";
  return "Ready";
};

export const group = (v) => {
  if (v.phase === "cooking") return "Cooking";
  if (v.phase === "cooked") return "Cooked";
  if (v.phase === "failed") return "Failed";
  return "Idle";
};

export const colors = { Idle: "blue", Cooking: "orange", Cooked: "teal", Failed: "pink" };

export const step = (action, from, to) => {
  switch (action) {
    case "Start": return "you start a cook";
    case "Pack":
    case "Panic": return "a task settles [packed or panicked]";
    case "Write": return "every task packed, so the file is written";
    case "Abort": return "the cook fails, so the old file stays";
    case "Done": return "you come back later";
    default: return null;
  }
};
