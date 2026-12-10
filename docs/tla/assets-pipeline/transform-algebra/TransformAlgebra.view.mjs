export const title = "Normalizing the transform of a Model";

export const state = (v) => {
  switch (v.phase) {
    case "start": return "Nothing read";
    case "read": return "Content imported";
    case "chosen": return "Root placement known";
    case "moving": return v.moved.length === 0 ? "Node 0 unplaced" : "Children moved";
    default: return v.warned ? "Model normalized, the cook warns" : "Model normalized";
  }
};

export const step = (action) => {
  switch (action) {
    case "YouReadTheContent": return "you point the cook at the source";
    case "YouChooseTheRoot": return "the settings choose the Node to cook";
    case "Node0LosesItsPlacement": return "node 0 takes no transform";
    case "YouMoveAChild": return "a child takes the rotation and the scale of the root [its translation is dropped]";
    case "TheModelIsNormalized": return "every child is moved, so the Model is placeable";
    case "Done": return "nothing more happens";
    default: return undefined;
  }
};
