const waiting = (v) => v.pending.length > 0;

export const title = "Cooking one glTF into one Model Asset File";

export const state = (v) => {
  switch (v.phase) {
    case "start": return "Nothing read";
    case "imported": return "Content imported";
    case "selected": return v.root === 0 ? "Whole scene chosen" : "One scene root chosen";
    case "cooked": return waiting(v) ? "Model built, textures asked for" : "Every texture packed";
    case "assembled": return "File assembled";
    case "written": return "Asset File written";
    default: return "Cook failed";
  }
};

export const step = (action) => {
  switch (action) {
    case "YouImport": return "you point the cook at the source";
    case "YouCookTheWholeScene": return "the settings name no root, so the whole scene is the Model";
    case "YouCookOneRoot": return "the settings name a scene root, so that subtree is the Model";
    case "YouNameARootThatIsNotThere": return "no scene root carries the name";
    case "TheModelCooks": return "the Model is built and its materials ask for their textures [one texture is one request]";
    case "TheModelDoesNotCook": return "the Model does not build";
    case "ATexturePacks": return "one texture packs";
    case "ATextureFailsToPack": return "a texture does not pack";
    case "TheFileAssembles": return "every request has its entry";
    case "TheFileWrites": return "the file lands, rows in identity order";
    case "Done": return "nothing more happens";
    default: return undefined;
  }
};
