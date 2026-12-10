const modelsLeft = (v) => v.modelPending.length > 0;
const texturesLeft = (v) => v.texturePending.length > 0;

export const title = "Cooking one glTF into a Model Collection Asset File";

export const state = (v) => {
  switch (v.phase) {
    case "start": return "Nothing read";
    case "imported": return "Content imported";
    case "named": return "One Model asked for per child";
    case "models": return modelsLeft(v) ? "Packing Models" : "Every Model packed";
    case "textures": return texturesLeft(v) ? "Packing the textures the Models read" : "Every texture packed";
    case "assembled": return "File assembled";
    case "written": return "Asset File written";
    default: return "Cook failed";
  }
};

export const step = (action) => {
  switch (action) {
    case "YouImport": return "you point the cook at the source";
    case "TheCollectionNamesItsModels": return "each child of the unnamed root becomes one Model [a repeated base name is dropped]";
    case "AModelPacks": return "a Model packs and its materials ask for their textures";
    case "AModelFails": return "a Model does not pack";
    case "ATexturePacks": return "one texture packs [two Models read it, so one entry]";
    case "ATextureFailsToPack": return "a texture does not pack";
    case "TheFileAssembles": return "every request has its entry";
    case "TheFileWrites": return "the file lands, rows in identity order";
    case "Done": return "nothing more happens";
    default: return undefined;
  }
};
