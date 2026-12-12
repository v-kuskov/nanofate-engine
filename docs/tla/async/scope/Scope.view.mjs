export const title = "One Scope of one Executor";

export const state = (v) => {
  if (v.phase === "returned") return "Returned";
  if (v.phase === "draining") return v.panics === 1 ? "Draining [a task panicked]" : "Draining";
  return "Spawning";
};

export const group = (v) => {
  if (v.phase === "returned") return "Returned";
  if (v.phase === "draining") return "Draining";
  return "Spawning";
};

export const colors = { Spawning: "blue", Draining: "orange", Returned: "teal" };

export const step = (action, from, to) => {
  switch (action) {
    case "Spawn": return "you spawn a task into the scope";
    case "Close": return "the closure returns, so the scope drains";
    case "Start": return "a worker takes a task";
    case "Finish": return "a task finishes";
    case "Panic": return "a task panics";
    case "Cancel": return "the scope cancels a task that has not started";
    case "Return": return "every task has settled, so the scope returns";
    case "Done": return "you come back later";
    default: return null;
  }
};
