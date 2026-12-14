import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { open, save } from "@tauri-apps/plugin-dialog";
import { openPath, openUrl, revealItemInDir } from "@tauri-apps/plugin-opener";
import noPreviewImage from "./assets/no-preview.png";
import { buildCcLinksExportPayload, summarizeCcLinksRows } from "./cc-links-export.js";
import {
  CONTENT_FILTERS,
  availableContentFilters,
  contentFilterCounts,
  primaryContentCategory,
  visibleItemsForFilter,
} from "./filter-logic.js";
import { initModal, showConfirm, showError, showSuccess, showWarning } from "./modal.js";
import {
  applySelectionClick,
  initialSelectedItems,
  selectAllVisible,
  selectNoneVisible,
} from "./selection-logic.js";

// Same stroke icon set as Veiga's S3CC Splitter (src/app.js buttonIcons);
// `link` is drawn in the same 20px / 1.7 stroke style for CC Links.
const buttonIcons = {
  export: `<svg class="btn-icon" viewBox="0 0 20 20" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true" focusable="false"><path d="M10 13V3"/><path d="m6.5 6.5 3.5-3.5 3.5 3.5"/><path d="M4 12.5v3A1.5 1.5 0 0 0 5.5 17h9a1.5 1.5 0 0 0 1.5-1.5v-3"/></svg>`,
  zip: `<svg class="btn-icon" viewBox="0 0 20 20" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true" focusable="false"><path d="m10 2 7 4v8l-7 4-7-4V6l7-4Z"/><path d="m3 6 7 4 7-4"/><path d="M10 10v8"/><path d="M8.5 3.2v2M11.5 3.2v2"/></svg>`,
  clear: `<svg class="btn-icon" viewBox="0 0 20 20" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true" focusable="false"><path d="M4 5h8"/><path d="M4 10h8"/><path d="M4 15h5"/><path d="m14 12 4 4m0-4-4 4"/><path d="M2.5 5h.01M2.5 10h.01M2.5 15h.01"/></svg>`,
  link: `<svg class="btn-icon" viewBox="0 0 20 20" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true" focusable="false"><path d="M8.5 11.5a3.5 3.5 0 0 0 5 0l2.5-2.5a3.5 3.5 0 0 0-5-5l-1 1"/><path d="M11.5 8.5a3.5 3.5 0 0 0-5 0L4 11a3.5 3.5 0 0 0 5 5l1-1"/></svg>`,
};

const I18N = {
  en: {
    langLabel: "Language:",
    chooseFile: "Open file or folder",
    chooseFileTip: "Select .sim, .sims3pack, .package or a valid .sims3/.sims3.backup save folder",
    chooseInputPrompt: "What do you want to select?",
    chooseInputFile: "File",
    chooseInputFolder: "Folder",
    chooseGameFolder: "Choose your Sims 3 game-data folder",
    chooseGameFolderPrompt: "Your Sims 3 game-data folder was not found. Choose the existing game folder under Electronic Arts in Documents or OneDrive (for example The Sims 3, Os Sims 3, Los Sims 3 or Les Sims 3) to load your Library and Save Games?",
    modeStandard: "Standard",
    modeLibrary: "Library",
    modeSave: "Save Game",
    librarySim: "Sim",
    libraryHousehold: "Household",
    libraryHouseholdLot: "Household + Lot",
    libraryLot: "Lot",
    refresh: "Refresh",
    analyzeCcs: "Analyze CCs",
    librarySearch: "Search Library",
    saveSearch: "Search Save Games",
    saveGames: "Save Games",
    world: "World",
    gender: "Gender",
    age: "Age",
    created: "Created",
    modified: "Modified",
    householdName: "Household",
    simCount: "Sims",
    lotSize: "Lot size",
    lotType: "Lot type",
    species: "Species",
    male: "Male",
    female: "Female",
    baby: "Baby",
    toddler: "Toddler",
    child: "Child",
    teen: "Teen",
    youngAdult: "Young Adult",
    adult: "Adult",
    elder: "Elder",
    human: "Human",
    horse: "Horse",
    cat: "Cat",
    dog: "Dog",
    littleDog: "Small Dog",
    residential: "Residential",
    community: "Community",
    hangout: "Hangout",
    noLibraryItems: "No items found.",
    noSaves: "No save games found.",
    oneFileOnly: "Only one file can be read at a time. Select one file, or a valid .sims3/.sims3.backup save folder.",
    chooseSave: "Choose Save Game",
    chooseSaveTip: "Select a The Sims 3 save folder (.sims3 or .sims3.backup)",
    organizeByUsage: "Organize by Usage",
    dropSaveHint: "Select or drag a .sims3 or .sims3.backup folder here",
    modsFolder: "Mods",
    modsFolderTip: "Where your .package files for the game are located",
    sims3Pack: "Sims3Pack",
    sims3PackTip: "Automatically detected The Sims 3 sources",
    downloads: "Downloads",
    dcbackup: "DCBackup",
    dccache: "DCCache",
    noSourceSelected: "No source selected",
    oneSourceSelected: "1 source selected",
    twoSourcesSelected: "2 sources selected",
    threeSourcesSelected: "3 sources selected",
    destFolder: "Destination",
    verify: "Verify CCs",
    export: "Copy CCs",
    zip: "Pack CCs",
    clear: "Clear List",
    verified: "Verified CCs ✔",
    none: "No CCs verified yet.",
    rightHint: "The list appears here after verification.",
    dropHint: "Select or drag here",
    scanning: "Scanning packages and matching compatible resources...",
    zipPreparing: "Preparing files...",
    cancelOperation: "Cancel",
    selectAll: "Select All",
    selectNone: "Select None",
    contentFilter: "Filter",
    filterAll: "All",
    searchPlaceholder: "Search by file name, Instance ID or TGI",
    categoryLabel: "Category",
    packageHeader: "Package",
    sourceLabel: "Source",
    instanceLabel: "Instance",
    tgiLabel: "TGI",
    selected: "selected",
    selectedOne: "selected",
    preview: "Preview",
    previewEmpty: "Select a package in the list to view its thumbnail.",
    found: "found:",
    references: "references",
    notFound: "not found",
    simsDetected: "Sims",
    worldsDetected: "worlds",
    missingTgis: "Missing TGIs",
    suppressedCandidates: "duplicates suppressed",
    ccLinks: "CC Links",
    ccLinksBack: "Back to CCs",
    ccLinksTitle: "CC Links",
    ccLinksSubtitle: "Match the selected CCs against your personal master catalog.",
    ccLinksMaster: "Master Catalog",
    ccLinksChooseMaster: "Choose spreadsheet",
    ccLinksMasterHint: "CSV and XLSX catalogs can be edited and saved here. XLS, XLSB and ODS remain read-only. A backup is created before every save.",
    ccLinksSaveMaster: "Save changes",
    ccLinksSavingMaster: "Saving...",
    ccLinksReadOnlyMaster: "This format is read-only.",
    ccLinksSavedMaster: "Master catalog updated.",
    ccLinksUpdated: "Updated",
    ccLinksAdded: "Added",
    ccLinksBackup: "Backup",
    exportFolderDialog: "Choose where to save the exported folder",
    exportSaveFolderDialog: "Choose where to save the Save Game folder",
    exportZipDialog: "Choose where to save the ZIP",
    exportSaveZipDialog: "Choose where to save the Save Game ZIP",
    ccLinksMatched: "Matched",
    ccLinksPossible: "Possible",
    ccLinksMissing: "Missing",
    ccLinksCreator: "Creator / Converter",
    ccLinksItem: "Item",
    ccLinksUrl: "URL",
    ccLinksUsedBy: "Used By",
    ccLinksTumblrHandle: "Tumblr @",
    ccLinksType: "Type",
    ccLinksEmpty: "Choose a master catalog to match the selected CCs.",
    ccLinksLoading: "Reading the catalog and matching CCs...",
    ccLinksDestination: "Export destination",
    ccLinksUseMatch: "Use match",
    ccLinksSearchGoogle: "Search Google",
    ccLinksNoUrl: "No URL",
    ccLinksMasterEntries: "catalog entries",
    ccLinksExportStandard: "Standard",
    ccLinksExportCompact: "Compact",
    ccLinksExportHelp: "Standard exports full CC information. Compact groups by Type + URL and removes repeated links. Compact requires Type.",
    ccLinksSaveDialog: "Save CC Links",
    ccLinksReadyForExport: "CCs with confirmed valid links",
    ccLinksPendingForExport: "CCs pending",
    ccLinksExportSuccess: "CC Links exported.",
    ccLinksExportedValid: "CCs with valid links exported",
    ccLinksMissingGenerated: "Missing CC Links report",
    ccLinksNoMissing: "No missing CC Links.",
    ccLinksSharedUrlWarning: "This URL is linked to more than one creator.",
    ccLinksMarkCollab: "Mark as collaboration",
    ccLinksCollabAllowed: "Shared URL accepted as a collaboration.",
    ccLinksAutosave: "Autosave",
    ccLinksSaveRow: "Save this CC",
    ccLinksPreview: "Preview",
    languageName: {
      en: "English",
      es: "Español",
      pt: "Português",
    },
  },
  es: {
    langLabel: "Idioma:",
    chooseFile: "Abrir archivo o carpeta",
    chooseFileTip: "Selecciona .sim, .sims3pack, .package o una carpeta válida .sims3/.sims3.backup",
    chooseInputPrompt: "¿Qué quieres seleccionar?",
    chooseInputFile: "Archivo",
    chooseInputFolder: "Carpeta",
    chooseGameFolder: "Elegir carpeta de datos de Los Sims 3",
    chooseGameFolderPrompt: "No se encontró la carpeta de datos del juego. Selecciona la carpeta existente dentro de Electronic Arts en Documentos u OneDrive (por ejemplo, Los Sims 3, The Sims 3, Os Sims 3 o Les Sims 3) para cargar la biblioteca y las partidas.",
    modeStandard: "Estándar",
    modeLibrary: "Biblioteca",
    modeSave: "Partida guardada",
    librarySim: "Sim",
    libraryHousehold: "Unidad doméstica",
    libraryHouseholdLot: "Unidad doméstica + Solar",
    libraryLot: "Solar",
    refresh: "Actualizar",
    analyzeCcs: "Analizar CCs",
    librarySearch: "Buscar en la biblioteca",
    saveSearch: "Buscar partidas guardadas",
    saveGames: "Partidas guardadas",
    world: "Mundo",
    gender: "Género",
    age: "Edad",
    created: "Creado",
    modified: "Modificado",
    householdName: "Unidad doméstica",
    simCount: "Sims",
    lotSize: "Tamaño del solar",
    lotType: "Tipo de solar",
    species: "Especie",
    male: "Masculino",
    female: "Femenino",
    baby: "Bebé",
    toddler: "Infante",
    child: "Niño",
    teen: "Adolescente",
    youngAdult: "Adulto joven",
    adult: "Adulto",
    elder: "Anciano",
    human: "Humano",
    horse: "Caballo",
    cat: "Gato",
    dog: "Perro",
    littleDog: "Perro pequeño",
    residential: "Residencial",
    community: "Comunitario",
    hangout: "Lugar de reunión",
    noLibraryItems: "No se encontraron elementos.",
    noSaves: "No se encontraron partidas guardadas.",
    oneFileOnly: "Solo se puede leer un archivo a la vez. Selecciona un archivo o una carpeta de partida .sims3/.sims3.backup válida.",
    chooseSave: "Elegir partida guardada",
    chooseSaveTip: "Selecciona una carpeta de partida de Los Sims 3 (.sims3 o .sims3.backup)",
    organizeByUsage: "Organizar por uso",
    dropSaveHint: "Selecciona o arrastra aquí una carpeta .sims3 o .sims3.backup",
    modsFolder: "Mods",
    modsFolderTip: "Dónde están tus archivos .package para el juego",
    sims3Pack: "Sims3Pack",
    sims3PackTip: "Fuentes de Los Sims 3 detectadas automáticamente",
    downloads: "Downloads",
    dcbackup: "DCBackup",
    dccache: "DCCache",
    noSourceSelected: "Ninguna fuente seleccionada",
    oneSourceSelected: "1 fuente seleccionada",
    twoSourcesSelected: "2 fuentes seleccionadas",
    threeSourcesSelected: "3 fuentes seleccionadas",
    destFolder: "Destino",
    verify: "Verificar CCs",
    export: "Copiar CCs",
    zip: "Empaquetar CCs",
    clear: "Limpiar lista",
    verified: "CCs Verificados ✔",
    none: "Ningún CC verificado aún.",
    rightHint: "La lista aparece aquí después de la verificación.",
    dropHint: "Selecciona o arrastra aquí",
    scanning: "Analizando packages y cruzando recursos compatibles...",
    zipPreparing: "Preparando archivos...",
    cancelOperation: "Cancelar",
    selectAll: "Seleccionar Todo",
    selectNone: "Deseleccionar Todo",
    contentFilter: "Filtro",
    filterAll: "Todos",
    searchPlaceholder: "Buscar por nombre de archivo, Instance ID o TGI",
    categoryLabel: "Categoría",
    packageHeader: "Paquete",
    sourceLabel: "Fuente",
    instanceLabel: "Instance",
    tgiLabel: "TGI",
    selected: "seleccionados",
    selectedOne: "seleccionado",
    preview: "Vista previa",
    previewEmpty: "Selecciona un archivo .package de la lista para ver su miniatura.",
    found: "encontrados:",
    references: "referencias",
    notFound: "no encontradas",
    simsDetected: "Sims",
    worldsDetected: "mundos",
    missingTgis: "TGIs no encontrados",
    suppressedCandidates: "duplicados suprimidos",
    ccLinks: "CC Links",
    ccLinksBack: "Volver a los CC",
    ccLinksTitle: "CC Links",
    ccLinksSubtitle: "Relaciona los CC seleccionados con tu catálogo maestro personal.",
    ccLinksMaster: "Catálogo maestro",
    ccLinksChooseMaster: "Elegir hoja de cálculo",
    ccLinksMasterHint: "Los catálogos CSV y XLSX se pueden editar y guardar aquí. XLS, XLSB y ODS siguen siendo de solo lectura. Se crea una copia de seguridad antes de cada guardado.",
    ccLinksSaveMaster: "Guardar cambios",
    ccLinksSavingMaster: "Guardando...",
    ccLinksReadOnlyMaster: "Este formato es de solo lectura.",
    ccLinksSavedMaster: "Catálogo maestro actualizado.",
    ccLinksUpdated: "Actualizados",
    ccLinksAdded: "Añadidos",
    ccLinksBackup: "Copia de seguridad",
    exportFolderDialog: "Elige dónde guardar la carpeta exportada",
    exportSaveFolderDialog: "Elige dónde guardar la carpeta de la partida",
    exportZipDialog: "Elige dónde guardar el ZIP",
    exportSaveZipDialog: "Elige dónde guardar el ZIP de la partida",
    ccLinksMatched: "Encontrados",
    ccLinksPossible: "Posibles",
    ccLinksMissing: "Sin identificar",
    ccLinksCreator: "Creador / Convertidor",
    ccLinksItem: "Elemento",
    ccLinksUrl: "URL",
    ccLinksUsedBy: "Utilizado por",
    ccLinksTumblrHandle: "Tumblr @",
    ccLinksType: "Tipo",
    ccLinksEmpty: "Elige un catálogo maestro para relacionar los CC seleccionados.",
    ccLinksLoading: "Leyendo el catálogo y relacionando CC...",
    ccLinksDestination: "Destino de exportación",
    ccLinksUseMatch: "Usar coincidencia",
    ccLinksSearchGoogle: "Buscar en Google",
    ccLinksNoUrl: "Sin URL",
    ccLinksMasterEntries: "entradas del catálogo",
    ccLinksExportStandard: "Estándar",
    ccLinksExportCompact: "Compacto",
    ccLinksExportHelp: "Estándar exporta la información completa. Compacto agrupa por Tipo + URL y elimina enlaces repetidos. Compacto requiere Tipo.",
    ccLinksSaveDialog: "Guardar CC Links",
    ccLinksReadyForExport: "CCs con enlaces válidos confirmados",
    ccLinksPendingForExport: "CCs pendientes",
    ccLinksExportSuccess: "CC Links exportados.",
    ccLinksExportedValid: "CCs con enlaces válidos exportados",
    ccLinksMissingGenerated: "Informe de CC sin enlaces",
    ccLinksNoMissing: "No hay CC Links pendientes.",
    ccLinksSharedUrlWarning: "Esta URL está asociada a más de un creador.",
    ccLinksMarkCollab: "Marcar como colaboración",
    ccLinksCollabAllowed: "URL compartida aceptada como colaboración.",
    ccLinksAutosave: "Guardado automático",
    ccLinksSaveRow: "Guardar este CC",
    ccLinksPreview: "Vista previa",
    languageName: {
      en: "English",
      es: "Español",
      pt: "Português",
    },
  },
  pt: {
    langLabel: "Idioma:",
    chooseFile: "Abrir arquivo ou pasta",
    chooseFileTip: "Selecione .sim, .sims3pack, .package ou uma pasta válida .sims3/.sims3.backup",
    chooseInputPrompt: "O que você deseja selecionar?",
    chooseInputFile: "Arquivo",
    chooseInputFolder: "Pasta",
    chooseGameFolder: "Selecionar pasta de dados do The Sims 3",
    chooseGameFolderPrompt: "A pasta de dados do jogo não foi encontrada. Selecione a pasta existente dentro de Electronic Arts em Documentos ou OneDrive (por exemplo, The Sims 3, Os Sims 3, Los Sims 3 ou Les Sims 3) para carregar a Biblioteca e os Save Games.",
    modeStandard: "Padrão",
    modeLibrary: "Biblioteca",
    modeSave: "Save Game",
    librarySim: "Sim",
    libraryHousehold: "Família",
    libraryHouseholdLot: "Família + Lote",
    libraryLot: "Lote",
    refresh: "Atualizar",
    analyzeCcs: "Analisar CCs",
    librarySearch: "Buscar na biblioteca",
    saveSearch: "Pesquisar Save Games",
    saveGames: "Save Games",
    world: "Mundo",
    gender: "Gênero",
    age: "Idade",
    created: "Criado",
    modified: "Modificado",
    householdName: "Família",
    simCount: "Sims",
    lotSize: "Tamanho do lote",
    lotType: "Tipo do lote",
    species: "Espécie",
    male: "Masculino",
    female: "Feminino",
    baby: "Bebê",
    toddler: "Criança pequena",
    child: "Criança",
    teen: "Adolescente",
    youngAdult: "Jovem Adulto",
    adult: "Adulto",
    elder: "Idoso",
    human: "Humano",
    horse: "Cavalo",
    cat: "Gato",
    dog: "Cachorro",
    littleDog: "Cachorro pequeno",
    residential: "Residencial",
    community: "Comunitário",
    hangout: "Ponto de encontro",
    noLibraryItems: "Nenhum item encontrado.",
    noSaves: "Nenhum Save Game encontrado.",
    oneFileOnly: "Só é possível ler um arquivo por vez. Selecione um arquivo ou uma pasta de Save .sims3/.sims3.backup válida.",
    chooseSave: "Selecionar Save Game",
    chooseSaveTip: "Selecione uma pasta de save do The Sims 3 (.sims3 ou .sims3.backup)",
    organizeByUsage: "Organizar por Uso",
    dropSaveHint: "Selecione ou arraste aqui uma pasta .sims3 ou .sims3.backup",
    modsFolder: "Mods",
    modsFolderTip: "Onde contém seus arquivos em .package para o jogo",
    sims3Pack: "Sims3Pack",
    sims3PackTip: "Fontes do The Sims 3 detectadas automaticamente",
    downloads: "Downloads",
    dcbackup: "DCBackup",
    dccache: "DCCache",
    noSourceSelected: "Nenhuma fonte selecionada",
    oneSourceSelected: "1 fonte selecionada",
    twoSourcesSelected: "2 fontes selecionadas",
    threeSourcesSelected: "3 fontes selecionadas",
    destFolder: "Destino",
    verify: "Verificar CCs",
    export: "Copiar CCs",
    zip: "Empacotar CCs",
    clear: "Limpar Lista",
    verified: "CCs Verificados ✔",
    none: "Nenhum CC verificado ainda.",
    rightHint: "A lista aparece aqui depois da verificação.",
    dropHint: "Selecione ou arraste aqui",
    scanning: "Analisando packages e cruzando recursos compatíveis...",
    zipPreparing: "Preparando arquivos...",
    cancelOperation: "Cancelar",
    selectAll: "Selecionar Tudo",
    selectNone: "Selecionar Nenhum",
    contentFilter: "Filtro",
    filterAll: "Todos",
    searchPlaceholder: "Buscar por nome do arquivo, Instance ID ou TGI",
    categoryLabel: "Categoria",
    packageHeader: "Package",
    sourceLabel: "Fonte",
    instanceLabel: "Instance",
    tgiLabel: "TGI",
    selected: "selecionados",
    selectedOne: "selecionado",
    preview: "Pré-visualização",
    previewEmpty: "Selecione um package da lista para visualizar a miniatura.",
    found: "encontrados:",
    references: "referências",
    notFound: "não encontradas",
    simsDetected: "Sims",
    worldsDetected: "mundos",
    missingTgis: "TGIs não encontrados",
    suppressedCandidates: "duplicados suprimidos",
    ccLinks: "CC Links",
    ccLinksBack: "Voltar aos CCs",
    ccLinksTitle: "CC Links",
    ccLinksSubtitle: "Relacione os CCs selecionados com sua planilha-mestra pessoal.",
    ccLinksMaster: "Planilha-mestra",
    ccLinksChooseMaster: "Escolher planilha",
    ccLinksMasterHint: "Planilhas CSV e XLSX podem ser editadas e salvas aqui. XLS, XLSB e ODS continuam somente leitura. Um backup é criado antes de cada salvamento.",
    ccLinksSaveMaster: "Salvar alterações",
    ccLinksSavingMaster: "Salvando...",
    ccLinksReadOnlyMaster: "Este formato é somente leitura.",
    ccLinksSavedMaster: "Planilha-mestra atualizada.",
    ccLinksUpdated: "Atualizados",
    ccLinksAdded: "Adicionados",
    ccLinksBackup: "Backup",
    exportFolderDialog: "Escolha onde salvar a pasta exportada",
    exportSaveFolderDialog: "Escolha onde salvar a pasta do Save Game",
    exportZipDialog: "Escolha onde salvar o ZIP",
    exportSaveZipDialog: "Escolha onde salvar o ZIP do Save Game",
    ccLinksMatched: "Encontrados",
    ccLinksPossible: "Possíveis",
    ccLinksMissing: "Não identificados",
    ccLinksCreator: "Criador / Conversor",
    ccLinksItem: "Item",
    ccLinksUrl: "URL",
    ccLinksUsedBy: "Usado por",
    ccLinksTumblrHandle: "Tumblr @",
    ccLinksType: "Tipo",
    ccLinksEmpty: "Escolha uma planilha-mestra para relacionar os CCs selecionados.",
    ccLinksLoading: "Lendo a planilha e relacionando os CCs...",
    ccLinksDestination: "Destino da exportação",
    ccLinksUseMatch: "Usar correspondência",
    ccLinksSearchGoogle: "Pesquisar no Google",
    ccLinksNoUrl: "Sem URL",
    ccLinksMasterEntries: "entradas no catálogo",
    ccLinksExportStandard: "Padrão",
    ccLinksExportCompact: "Compacto",
    ccLinksExportHelp: "Padrão exporta as informações completas dos CCs. Compacto agrupa por Tipo + URL e remove links repetidos. Compacto exige Tipo.",
    ccLinksSaveDialog: "Salvar CC Links",
    ccLinksReadyForExport: "CCs com links válidos confirmados",
    ccLinksPendingForExport: "CCs pendentes",
    ccLinksExportSuccess: "CC Links exportados.",
    ccLinksExportedValid: "CCs com links válidos exportados",
    ccLinksMissingGenerated: "Relatório de CCs sem links",
    ccLinksNoMissing: "Nenhum CC Link pendente.",
    ccLinksSharedUrlWarning: "Esta URL está associada a mais de um criador.",
    ccLinksMarkCollab: "Marcar como colaboração",
    ccLinksCollabAllowed: "URL compartilhada aceita como colaboração.",
    ccLinksAutosave: "Salvar automaticamente",
    ccLinksSaveRow: "Salvar este CC",
    ccLinksPreview: "Pré-visualização",
    languageName: {
      en: "English",
      es: "Español",
      pt: "Português",
    },
  },
};


const FILTER_LABELS = {
  en: {},
  pt: {
    "Hair":"Cabelo","Facial Hair":"Pelos Faciais","Eyebrows":"Sobrancelhas","Body Hair":"Pelos Corporais",
    "Clothes":"Roupas","Shoes":"Calçados","Accessories":"Acessórios","Makeup":"Maquiagem","Eyes":"Olhos",
    "Skin Details":"Detalhes da Pele","Tattoos":"Tatuagens","Teeth":"Dentes","Face Parts":"Partes do Rosto",
    "Pet Parts":"Partes de Animais","Pet Coats":"Pelagens de Animais","Pet Accessories":"Acessórios de Animais",
    "Other CASP":"Outros CASP","Sliders":"Sliders","Skins":"Peles","Comfort":"Conforto","Surfaces":"Superfícies",
    "Storage":"Armazenamento","Appliances":"Eletrodomésticos","Electronics":"Eletrônicos","Plumbing":"Hidráulica",
    "Lighting":"Iluminação","Decor":"Decoração","Entertainment":"Entretenimento","Kids":"Infantil","Vehicles":"Veículos",
    "Pets":"Animais","Show Stage":"Palco de Show","Resort":"Resort","Debug":"Debug","Other Objects":"Outros Objetos",
    "Doors & Arches":"Portas e Arcos","Windows":"Janelas","Fences & Gates":"Cercas e Portões",
    "Stairs & Railings":"Escadas e Corrimões","Columns":"Colunas","Foundations":"Fundações","Walls":"Paredes",
    "Floors":"Pisos","Ceilings":"Tetos","Roofs":"Telhados","Fireplaces & Chimneys":"Lareiras e Chaminés",
    "Plants & Rocks":"Plantas e Pedras","Terrain Paints":"Pinturas de Terreno","Terrain Tools":"Ferramentas de Terreno",
    "Pools & Fountains":"Piscinas e Fontes","Elevators":"Elevadores","Rabbit Holes":"Rabbit Holes",
    "Building Shells":"Estruturas de Edifícios","Landmarks":"Marcos","Blueprints":"Projetos",
    "Resort Objects":"Objetos de Resort","Other Build":"Outros de Construção"
  },
  es: {
    "Hair":"Cabello","Facial Hair":"Vello Facial","Eyebrows":"Cejas","Body Hair":"Vello Corporal","Clothes":"Ropa",
    "Shoes":"Calzado","Accessories":"Accesorios","Makeup":"Maquillaje","Eyes":"Ojos","Skin Details":"Detalles de la Piel",
    "Tattoos":"Tatuajes","Teeth":"Dientes","Face Parts":"Partes del Rostro","Pet Parts":"Partes de Mascotas",
    "Pet Coats":"Pelajes de Mascotas","Pet Accessories":"Accesorios de Mascotas","Other CASP":"Otros CASP",
    "Sliders":"Sliders","Skins":"Pieles","Comfort":"Comodidad","Surfaces":"Superficies","Storage":"Almacenamiento",
    "Appliances":"Electrodomésticos","Electronics":"Electrónica","Plumbing":"Fontanería","Lighting":"Iluminación",
    "Decor":"Decoración","Entertainment":"Entretenimiento","Kids":"Infantil","Vehicles":"Vehículos","Pets":"Mascotas",
    "Show Stage":"Escenario","Resort":"Resort","Debug":"Debug","Other Objects":"Otros Objetos",
    "Doors & Arches":"Puertas y Arcos","Windows":"Ventanas","Fences & Gates":"Cercas y Portones",
    "Stairs & Railings":"Escaleras y Barandillas","Columns":"Columnas","Foundations":"Cimientos","Walls":"Paredes",
    "Floors":"Suelos","Ceilings":"Techos Interiores","Roofs":"Tejados","Fireplaces & Chimneys":"Chimeneas",
    "Plants & Rocks":"Plantas y Rocas","Terrain Paints":"Pinturas de Terreno","Terrain Tools":"Herramientas de Terreno",
    "Pools & Fountains":"Piscinas y Fuentes","Elevators":"Ascensores","Rabbit Holes":"Madrigueras",
    "Building Shells":"Estructuras de Edificios","Landmarks":"Lugares Emblemáticos","Blueprints":"Planos",
    "Resort Objects":"Objetos de Resort","Other Build":"Otros de Construcción"
  }
};

const STORAGE_KEYS = Object.freeze({
  modsFolder: "veigaS3ccPacker.lastModsFolder",
  exportFolder: "veigaS3ccPacker.lastExportFolder",
  ccLinksExportFolder: "veigaS3ccPacker.lastCcLinksExportFolder",
  gameRoot: "veigaS3ccPacker.lastSims3Root",
});

const state = {
  lang: getSystemLanguage(),
  inputMode: "standard",
  mainTab: "standard",
  organizeByUsage: true,
  library: {
    items: [],
    kind: "sim",
    selectedId: "",
    search: "",
    loading: false,
    loaded: false,
  },
  saves: {
    items: [],
    selectedId: "",
    search: "",
    loading: false,
    loaded: false,
  },
  analysisOwner: "standard",
  libraryResultsModalOpen: false,
  saveResultsModalOpen: false,
  analysisSessions: {
    standard: null,
    library: null,
    save: null,
  },
  selectedFile: "",
  modsFolder: localStorage.getItem(STORAGE_KEYS.modsFolder) || "",
  destinationFolder: localStorage.getItem(STORAGE_KEYS.exportFolder) || "",
  sims3Sources: {
    rootFolder: "",
    downloadsFolder: "",
    dcbackupFolder: "",
    dccacheFolder: "",
    downloadsAvailable: false,
    dcbackupAvailable: false,
    dccacheAvailable: false,
    message: "",
  },
  sims3Enabled: {
    downloads: false,
    dcbackup: false,
    dccache: false,
  },
  isVerifying: false,
  verifyProgress: 0,
  verifyMessage: "",
  verifyProcessed: 0,
  verifyTotal: 0,
  isZipping: false,
  zipProgress: 0,
  zipMessage: "",
  operationCancelRequested: false,
  foundItems: [],
  selectedItems: initialSelectedItems(),
  search: "",
  activeContentFilter: "all",
  selectionAnchorId: null,
  isContentFilterOpen: false,
  verifyStats: null,
  previewItem: null,
  isLangMenuOpen: false,
  isSims3PackOpen: false,
  currentPage: "packer",
  ccLinks: {
    masterFile: localStorage.getItem("veigaS3ccPacker.ccLinksMasterFile") || "",
    rows: [],
    masterEntries: 0,
    filter: "matched",
    isLoading: false,
    isSaving: false,
    isDirty: false,
    sourceSignature: "",
    creatorProfiles: [],
    allowedSharedUrls: new Set(),
    autoSave: localStorage.getItem("veigaS3ccPacker.ccLinksAutoSave") === "true",
    exportMode: localStorage.getItem("veigaS3ccPacker.ccLinksExportMode") || "standard",
  },
};

let ccLinksAutosaveTimer = null;

function getSystemLanguage() {
  const raw = (navigator.language || "en").toLowerCase();
  if (raw.startsWith("pt")) return "pt";
  if (raw.startsWith("es")) return "es";
  return "en";
}

const el = {
  packerPage: document.querySelector("#packer-page"),
  libraryPage: document.querySelector("#library-page"),
  savePage: document.querySelector("#save-page"),
  ccLinksPage: document.querySelector("#cc-links-page"),
  langLabel: document.querySelector("#lang-label"),
  langDropdown: document.querySelector("#lang-dropdown"),
  langToggleBtn: document.querySelector("#lang-toggle-btn"),
  langCurrentCode: document.querySelector("#lang-current-code"),
  langToggleIcon: document.querySelector("#lang-toggle-icon"),
  langMenu: document.querySelector("#lang-menu"),
  langMenuItems: document.querySelectorAll(".lang-menu-item"),
  modeStandardBtn: document.querySelector("#mode-standard-btn"),
  modeLibraryBtn: document.querySelector("#mode-library-btn"),
  modeSaveBtn: document.querySelector("#mode-save-btn"),
  organizeUsageBlock: document.querySelector("#organize-usage-block"),
  organizeByUsage: document.querySelector("#organize-by-usage"),
  organizeByUsageLabel: document.querySelector("#organize-by-usage-label"),
  pickFileBtn: document.querySelector("#pick-file-btn"),
  pickModsBtn: document.querySelector("#pick-mods-btn"),
  pickSims3PackBtn: document.querySelector("#pick-sims3pack-btn"),
  sims3PackLabel: document.querySelector("#sims3pack-btn-label"),
  sims3PackToggleIcon: document.querySelector("#sims3pack-toggle-icon"),
  sims3PackBlock: document.querySelector("#sims3pack-block"),
  sims3PackMenu: document.querySelector("#sims3pack-menu"),
  sourceDownloads: document.querySelector("#source-downloads"),
  sourceDCBackup: document.querySelector("#source-dcbackup"),
  sourceDCCache: document.querySelector("#source-dccache"),
  sourceDownloadsLabel: document.querySelector("#source-downloads-label"),
  sourceDCBackupLabel: document.querySelector("#source-dcbackup-label"),
  sourceDCCacheLabel: document.querySelector("#source-dccache-label"),
  verifyBtn: document.querySelector("#verify-btn"),
  exportBtn: document.querySelector("#export-btn"),
  zipBtn: document.querySelector("#zip-btn"),
  ccLinksBtn: document.querySelector("#cc-links-btn"),
  clearBtn: document.querySelector("#clear-btn"),
  selectAllBtn: document.querySelector("#select-all-btn"),
  selectNoneBtn: document.querySelector("#select-none-btn"),
    selectVisible: document.querySelector("#select-visible"),
  searchInput: document.querySelector("#results-search-input"),
  contentFilter: document.querySelector("#content-filter"),
  contentFilterLabel: document.querySelector("#content-filter-label"),
  contentFilterDropdown: document.querySelector("#content-filter-dropdown"),
  contentFilterToggleBtn: document.querySelector("#content-filter-toggle-btn"),
  contentFilterCurrent: document.querySelector("#content-filter-current"),
  contentFilterToggleIcon: document.querySelector("#content-filter-toggle-icon"),
  contentFilterMenu: document.querySelector("#content-filter-menu"),
  selectedCount: document.querySelector("#selected-count"),
  fileDropZone: document.querySelector("#file-drop-zone"),
  dropHint: document.querySelector("#drop-hint"),
  filePath: document.querySelector("#selected-file-path"),
  modsPath: document.querySelector("#mods-folder-path"),
  downloadsPath: document.querySelector("#downloads-folder-path"),
  emptyState: document.querySelector("#empty-state"),
  progressState: document.querySelector("#progress-state"),
  resultsState: document.querySelector("#results-state"),
  standardResultsHost: document.querySelector(".right-panel"),
  analysisResultsOverlay: document.querySelector("#analysis-results-overlay"),
  analysisResultsModal: document.querySelector("#analysis-results-modal"),
  analysisResultsBody: document.querySelector("#analysis-results-body"),
  analysisResultsClose: document.querySelector("#analysis-results-close"),
  progressTitle: document.querySelector("#progress-title"),
  progressMessage: document.querySelector("#progress-message"),
  progressBar: document.querySelector("#progress-bar"),
  progressValue: document.querySelector("#progress-value"),
  progressCount: document.querySelector("#progress-count"),
  operationProgress: document.querySelector("#operation-progress"),
  operationProgressTitle: document.querySelector("#operation-progress-title"),
  operationProgressText: document.querySelector("#operation-progress-text"),
  operationProgressPercent: document.querySelector("#operation-progress-percent"),
  operationProgressTrack: document.querySelector("#operation-progress-track"),
  operationProgressBar: document.querySelector("#operation-progress-bar"),
  operationProgressCount: document.querySelector("#operation-progress-count"),
  cancelOperationBtn: document.querySelector("#cancel-operation-btn"),
  resultsTitle: document.querySelector("#results-title"),
  resultsSummary: document.querySelector("#results-summary"),
  missingKeysDetails: document.querySelector("#missing-keys-details"),
  missingKeysSummary: document.querySelector("#missing-keys-summary"),
  missingKeysList: document.querySelector("#missing-keys-list"),
  packageList: document.querySelector("#package-list"),
  packageListHeaderPackage: document.querySelector("#package-list-header-package"),
  packageListHeaderCategory: document.querySelector("#package-list-header-category"),
  previewTitle: document.querySelector("#preview-title"),
  previewThumb: document.querySelector("#preview-thumb"),
  previewEmpty: document.querySelector("#preview-empty"),
  previewName: document.querySelector("#preview-name"),
  previewMeta: document.querySelector("#preview-meta"),
  previewPath: document.querySelector("#preview-path"),
  previewCard: document.querySelector("#preview-card"),
  libraryTabs: document.querySelectorAll("[data-library-kind]"),
  librarySearch: document.querySelector("#library-search"),
  libraryGrid: document.querySelector("#library-grid"),
  libraryPreview: document.querySelector("#library-preview"),
  libraryPreviewThumb: document.querySelector("#library-preview-thumb"),
  libraryPreviewKind: document.querySelector("#library-preview-kind"),
  libraryPreviewName: document.querySelector("#library-preview-name"),
  libraryPreviewFile: document.querySelector("#library-preview-file"),
  libraryPreviewMeta: document.querySelector("#library-preview-meta"),
  libraryAnalyzeBtn: document.querySelector("#library-analyze-btn"),
  saveListTitle: document.querySelector("#save-list-title"),
  saveSearch: document.querySelector("#save-search"),
  saveList: document.querySelector("#save-list"),
  saveDetail: document.querySelector("#save-detail"),
  savePreviewThumb: document.querySelector("#save-preview-thumb"),
  savePreviewKind: document.querySelector("#save-preview-kind"),
  saveDetailName: document.querySelector("#save-detail-name"),
  saveDetailFile: document.querySelector("#save-detail-file"),
  saveDetailMeta: document.querySelector("#save-detail-meta"),
  saveAnalyzeBtn: document.querySelector("#save-analyze-btn"),
  auxResults: document.querySelector("#aux-results"),
  auxResultsTitle: document.querySelector("#aux-results-title"),
  auxSearch: document.querySelector("#aux-results-search"),
  auxFilter: document.querySelector("#aux-results-filter"),
  auxList: document.querySelector("#aux-package-list"),
  auxPreviewThumb: document.querySelector("#aux-preview-thumb"),
  auxPreviewName: document.querySelector("#aux-preview-name"),
  auxPreviewMeta: document.querySelector("#aux-preview-meta"),
  auxExportBtn: document.querySelector("#aux-export-btn"),
  auxZipBtn: document.querySelector("#aux-zip-btn"),
  auxCcLinksBtn: document.querySelector("#aux-cc-links-btn"),
  ccLinksBackBtn: document.querySelector("#cc-links-back-btn"),
  ccLinksBackLabel: document.querySelector("#cc-links-back-label"),
  ccLinksTitle: document.querySelector("#cc-links-title"),
  ccLinksSubtitle: document.querySelector("#cc-links-subtitle"),
  ccLinksMasterLabel: document.querySelector("#cc-links-master-label"),
  ccLinksPickMasterBtn: document.querySelector("#cc-links-pick-master-btn"),
  ccLinksSaveMasterBtn: document.querySelector("#cc-links-save-master-btn"),
  ccLinksAutosave: document.querySelector("#cc-links-autosave"),
  ccLinksAutosaveLabel: document.querySelector("#cc-links-autosave-label"),
  ccLinksMasterPath: document.querySelector("#cc-links-master-path"),
  ccLinksMasterHint: document.querySelector("#cc-links-master-hint"),
  ccLinksMatchedCount: document.querySelector("#cc-links-matched-count"),
  ccLinksPossibleCount: document.querySelector("#cc-links-possible-count"),
  ccLinksMissingCount: document.querySelector("#cc-links-missing-count"),
  ccLinksMatchedLabel: document.querySelector("#cc-links-matched-label"),
  ccLinksPossibleLabel: document.querySelector("#cc-links-possible-label"),
  ccLinksMissingLabel: document.querySelector("#cc-links-missing-label"),
  ccLinksFilterButtons: document.querySelectorAll("[data-cc-filter]"),
  ccLinksCreatorHeader: document.querySelector("#cc-links-creator-header"),
  ccLinksItemHeader: document.querySelector("#cc-links-item-header"),
  ccLinksUrlHeader: document.querySelector("#cc-links-url-header"),
  ccLinksUsedHeader: document.querySelector("#cc-links-used-header"),
  ccLinksEmpty: document.querySelector("#cc-links-empty"),
  ccLinksLoading: document.querySelector("#cc-links-loading"),
  ccLinksResults: document.querySelector("#cc-links-results"),
  ccLinksList: document.querySelector("#cc-links-list"),  ccLinksExportButtons: document.querySelectorAll(".cc-export-btn"),
  ccLinksStandardMode: document.querySelector("#cc-links-export-standard"),
  ccLinksCompactMode: document.querySelector("#cc-links-export-compact"),
  ccLinksStandardLabel: document.querySelector("#cc-links-export-standard-label"),
  ccLinksCompactLabel: document.querySelector("#cc-links-export-compact-label"),
  ccLinksExportHelp: document.querySelector("#cc-links-export-help"),
  ccLinksExportSummary: document.querySelector("#cc-links-export-summary"),
};

function t(key) {
  return I18N[state.lang][key] ?? key;
}

function sourceCountText(count) {
  if (count === 1) return t("oneSourceSelected");
  if (count === 2) return t("twoSourcesSelected");
  if (count === 3) return t("threeSourcesSelected");
  return t("noSourceSelected");
}

function selectedSourceCount() {
  return ["downloads", "dcbackup", "dccache"].filter((key) => state.sims3Enabled[key]).length;
}

function hasUsableSims3Source() {
  return ["downloads", "dcbackup", "dccache"].some(
    (key) => state.sims3Enabled[key] && state.sims3Sources[`${key}Available`],
  );
}

function closeMenus() {
  state.isLangMenuOpen = false;
  state.isSims3PackOpen = false;
  state.isContentFilterOpen = false;
}

function filterLabel(value) {
  if (value === "all") return t("filterAll");
  return FILTER_LABELS[state.lang]?.[value] || value;
}

function normalizedInstanceQuery(query) {
  const compact = String(query || "").trim().replace(/^0x/i, "").replace(/[^0-9a-f]/gi, "");
  if (!compact || compact.length > 16) return null;
  return compact.toUpperCase().padStart(16, "0");
}

function itemMatchesSearch(item, query) {
  const normalized = String(query || "").trim().toLowerCase();
  if (!normalized) return true;
  const haystack = [
    item?.name, item?.outputFileName, item?.path, item?.containerPath,
    item?.sourceType, item?.details,
    ...(Array.isArray(item?.selectedKeys) ? item.selectedKeys : []),
  ].filter(Boolean).join("\n").toLowerCase();
  if (haystack.includes(normalized)) return true;
  const instance = normalizedInstanceQuery(normalized);
  if (!instance) return false;
  return (item?.selectedKeys || []).some((compound) =>
    String(compound).split("||").some((key) => {
      const parts = key.split("-");
      return parts.length >= 3 && parts[2].replace(/^0x/i, "").toUpperCase().padStart(16, "0") === instance;
    })
  );
}

function getVisibleFoundItems() {
  return visibleItemsForFilter(state.foundItems, state.activeContentFilter)
    .filter((item) => itemMatchesSearch(item, state.search));
}

function renderContentFilter() {
  if (!el.contentFilterMenu) return;
  const counts = contentFilterCounts(state.foundItems);
  const filters = availableContentFilters(state.foundItems);
  if (!filters.some((filter) => filter.value === state.activeContentFilter)) {
    state.activeContentFilter = "all";
  }
  const active = filters.find((filter) => filter.value === state.activeContentFilter) || CONTENT_FILTERS[0];
  el.contentFilterLabel.textContent = `${t("contentFilter")}:`;
  el.contentFilterCurrent.textContent = `${filterLabel(active.value)} (${counts[active.value] ?? 0})`;
  el.contentFilterToggleBtn.setAttribute("aria-expanded", String(state.isContentFilterOpen));
  el.contentFilterToggleIcon.className = `fa-solid ${state.isContentFilterOpen ? "fa-angle-up" : "fa-angle-down"}`;
  el.contentFilterMenu.classList.toggle("hidden", !state.isContentFilterOpen);
  el.contentFilterMenu.innerHTML = "";
  for (const filter of filters) {
    const button = document.createElement("button");
    const activeFilter = filter.value === state.activeContentFilter;
    button.type = "button";
    button.className = "lang-menu-item content-filter-menu-item" + (activeFilter ? " active" : "");
    button.textContent = `${filterLabel(filter.value)} (${counts[filter.value] ?? 0})`;
    button.disabled = activeFilter;
    button.addEventListener("click", (event) => {
      event.stopPropagation();
      state.activeContentFilter = filter.value;
      state.isContentFilterOpen = false;
      state.selectionAnchorId = null;
      if (state.previewItem && !getVisibleFoundItems().some((item) => item.id === state.previewItem.id)) {
        state.previewItem = null;
      }
      render();
    });
    el.contentFilterMenu.appendChild(button);
  }
}

function handleSelectionClick(id, event) {
  const result = applySelectionClick({
    selectedItems: state.selectedItems,
    visibleItems: getVisibleFoundItems(),
    id,
    checked: event.currentTarget.checked,
    shiftKey: event.shiftKey,
    selectionAnchorId: state.selectionAnchorId,
  });
  state.selectedItems = result.selectedItems;
  state.selectionAnchorId = result.selectionAnchorId;
  render();
}

function currentSelectedItems() {
  const selectedIds = new Set(state.selectedItems);
  return state.foundItems.filter((item) => selectedIds.has(item.id));
}

function setInputMode(mode) {
  const next = mode === "save" ? "save" : "standard";
  if (state.inputMode === next) return;
  state.inputMode = next;
  state.organizeByUsage = false;
  state.selectedFile = "";
  clearResults(false);
  render();
}

function setLang(lang) {
  const refreshLibrary = state.library.items.length > 0;
  state.lang = lang;
  state.isLangMenuOpen = false;
  render();
  if (refreshLibrary) void scanLibrary({ preserveScroll: true });
}

function syncAnalysisResultsModal() {
  const ownerIsOpen =
    (state.analysisOwner === "library" && state.libraryResultsModalOpen) ||
    (state.analysisOwner === "save" && state.saveResultsModalOpen);
  const busy = state.isVerifying || state.isZipping;
  const shouldOpen =
    ownerIsOpen &&
    !busy &&
    state.currentPage === "packer" &&
    state.mainTab === state.analysisOwner;

  if (shouldOpen) {
    if (el.progressState?.parentElement !== el.analysisResultsBody) {
      el.analysisResultsBody?.appendChild(el.progressState);
    }
    if (el.resultsState?.parentElement !== el.analysisResultsBody) {
      el.analysisResultsBody?.appendChild(el.resultsState);
    }
  } else if (el.standardResultsHost) {
    if (el.progressState?.parentElement !== el.standardResultsHost) {
      el.standardResultsHost.appendChild(el.progressState);
    }
    if (el.resultsState?.parentElement !== el.standardResultsHost) {
      el.standardResultsHost.appendChild(el.resultsState);
    }
  }

  const wasOpen = el.analysisResultsOverlay && !el.analysisResultsOverlay.classList.contains("hidden");
  el.analysisResultsOverlay?.classList.toggle("hidden", !shouldOpen);
  el.analysisResultsOverlay?.setAttribute("aria-hidden", String(!shouldOpen));
  if (shouldOpen && !wasOpen) el.analysisResultsModal?.focus();
}

function closeAnalysisResultsModal() {
  if (state.analysisOwner === "library") state.libraryResultsModalOpen = false;
  if (state.analysisOwner === "save") state.saveResultsModalOpen = false;
  closeMenus();
  render();
}

function syncOperationProgress(busy = state.isVerifying || state.isZipping) {
  if (!el.operationProgress) return;
  const value = Math.max(0, Math.min(100, Number(state.isZipping ? state.zipProgress : state.verifyProgress) || 0));
  el.operationProgressTitle.textContent = state.isZipping ? t("zip") : t("verify");
  el.operationProgressText.textContent = state.isZipping
    ? (state.zipMessage || t("zipPreparing"))
    : (state.verifyMessage || t("scanning"));
  el.operationProgressPercent.textContent = `${value}%`;
  el.operationProgressBar.style.width = `${value}%`;
  el.operationProgressTrack.setAttribute("aria-valuenow", String(value));
  if (el.operationProgressCount) {
    const total = state.isZipping ? 0 : Number(state.verifyTotal || 0);
    const processed = Math.min(Number(state.verifyProcessed || 0), total);
    const locale = scanCountLocale();
    el.operationProgressCount.textContent =
      `${processed.toLocaleString(locale)} / ${total.toLocaleString(locale)}`;
  }
  if (el.cancelOperationBtn) {
    el.cancelOperationBtn.disabled = state.operationCancelRequested;
    el.cancelOperationBtn.textContent = t("cancelOperation");
  }
  el.operationProgress.classList.toggle("hidden", !busy);
  el.operationProgress.setAttribute("aria-hidden", String(!busy));
}

async function cancelCurrentOperation() {
  if ((!state.isVerifying && !state.isZipping) || state.operationCancelRequested) return;
  state.operationCancelRequested = true;
  if (el.cancelOperationBtn) {
    el.cancelOperationBtn.disabled = true;
    el.cancelOperationBtn.textContent = t("cancelOperation");
  }
  syncOperationProgress();
  try {
    await invoke("cancel_operation");
  } catch (error) {
    console.error("Could not request operation cancellation:", error);
  }
}

function render() {
  if (el.selectVisible) {
    const visible = getVisibleFoundItems();
    const selectedVisible = visible.filter((item) => state.selectedItems.includes(item.id)).length;
    el.selectVisible.checked = visible.length > 0 && selectedVisible === visible.length;
    el.selectVisible.indeterminate = selectedVisible > 0 && selectedVisible < visible.length;
    el.selectVisible.disabled = visible.length === 0;
  }
  // Rebuilding a list resets its scroll position. Preserve every scrollable
  // list across renders so selecting an item never makes the view jump up.
  const scrollPositions = [el.packageList, el.libraryGrid, el.saveList, el.ccLinksList]
    .filter(Boolean)
    .map((node) => [node, node.scrollTop, node.scrollLeft]);
  const onCcLinksPage = state.currentPage === "cc-links";
  el.packerPage?.classList.toggle("hidden", onCcLinksPage || state.mainTab !== "standard");
  el.libraryPage?.classList.toggle("hidden", onCcLinksPage || state.mainTab !== "library");
  el.savePage?.classList.toggle("hidden", onCcLinksPage || state.mainTab !== "save");
  el.ccLinksPage?.classList.toggle("hidden", !onCcLinksPage);
  el.langLabel.textContent = t("langLabel");
  el.modeStandardBtn.textContent = t("modeStandard");
  el.modeLibraryBtn.textContent = t("modeLibrary");
  el.modeSaveBtn.textContent = t("modeSave");
  el.modeStandardBtn.classList.toggle("active", state.mainTab === "standard");
  el.modeLibraryBtn.classList.toggle("active", state.mainTab === "library");
  el.modeSaveBtn.classList.toggle("active", state.mainTab === "save");
  el.pickFileBtn.textContent = t("chooseFile");
  el.pickFileBtn.title = t("chooseFileTip");
  el.organizeUsageBlock.classList.add("hidden");
  el.organizeByUsage.checked = true;
  el.organizeByUsageLabel.textContent = t("organizeByUsage");
  el.pickModsBtn.textContent = t("modsFolder");
  el.pickModsBtn.title = t("modsFolderTip");
  el.sims3PackLabel.textContent = t("sims3Pack");
  el.pickSims3PackBtn.title = state.sims3Sources.message || t("sims3PackTip");
  el.sourceDownloadsLabel.textContent = t("downloads");
  el.sourceDCBackupLabel.textContent = t("dcbackup");
  el.sourceDCCacheLabel.textContent = t("dccache");
  el.verifyBtn.textContent = t("verify");
  el.exportBtn.innerHTML = `${buttonIcons.export}<span>${t("export")}</span>`;
  el.zipBtn.innerHTML = `${buttonIcons.zip}<span>${t("zip")}</span>`;
  el.ccLinksBtn.innerHTML = `${buttonIcons.link}<span>${t("ccLinks")}</span>`;
  el.clearBtn.innerHTML = `${buttonIcons.clear}<span>${t("clear")}</span>`;

  if (el.selectAllBtn) el.selectAllBtn.textContent = t("selectAll");
  if (el.selectNoneBtn) el.selectNoneBtn.textContent = t("selectNone");
  if (el.searchInput) {
    el.searchInput.placeholder = t("searchPlaceholder");
    el.searchInput.setAttribute("aria-label", t("searchPlaceholder"));
  }

  el.dropHint.querySelector(".drop-hint-title")?.replaceChildren(t("dropHint"));
  el.emptyState.innerHTML = `<div><div>${t("none")}</div><div class="state-subtitle">${t("rightHint")}</div></div>`;
  el.progressTitle.textContent = state.isZipping ? t("zip") : t("verify");
  el.progressMessage.textContent = state.isZipping
    ? (state.zipMessage || t("zipPreparing"))
    : (state.verifyMessage || t("scanning"));
  el.resultsTitle.textContent = t("verified");
  if (el.packageListHeaderPackage) el.packageListHeaderPackage.textContent = t("packageHeader");
  if (el.packageListHeaderCategory) el.packageListHeaderCategory.textContent = t("categoryLabel");
  el.previewTitle.textContent = t("preview");
  el.previewEmpty.textContent = t("previewEmpty");

  if (el.selectedCount) {
    el.selectedCount.textContent = `${state.selectedItems.length} ${t(state.selectedItems.length === 1 ? "selectedOne" : "selected")}`;
  }

  el.langCurrentCode.textContent = state.lang.toUpperCase();
  el.langToggleBtn.title = state.lang.toUpperCase();
  el.langToggleBtn.setAttribute("aria-expanded", String(state.isLangMenuOpen));
  el.langMenu.classList.toggle("hidden", !state.isLangMenuOpen);
  el.langToggleIcon.className = `fa-solid ${state.isLangMenuOpen ? "fa-angle-up" : "fa-angle-down"}`;

  el.langMenuItems.forEach((button) => {
    const isActive = button.dataset.lang === state.lang;
    button.classList.toggle("hidden", isActive);
    button.classList.toggle("active", isActive);
    // Same as Splitter/Manager: the selected abbreviation is already shown in
    // the trigger, so its option is hidden and ARIA tracks the choice.
    button.hidden = isActive;
    button.setAttribute("aria-hidden", String(isActive));
    button.setAttribute("aria-selected", String(isActive));
    button.title = button.dataset.lang.toUpperCase();
  });

  el.sims3PackMenu.classList.toggle("hidden", !state.isSims3PackOpen);
  el.pickSims3PackBtn.setAttribute("aria-expanded", String(state.isSims3PackOpen));
  el.sims3PackToggleIcon.className = `fa-solid ${state.isSims3PackOpen ? "fa-angle-up" : "fa-angle-down"}`;
  el.sourceDownloads.checked = state.sims3Enabled.downloads;
  el.sourceDCBackup.checked = state.sims3Enabled.dcbackup;
  el.sourceDCCache.checked = state.sims3Enabled.dccache;
  el.sourceDownloads.disabled = !state.sims3Sources.downloadsAvailable;
  el.sourceDCBackup.disabled = !state.sims3Sources.dcbackupAvailable;
  el.sourceDCCache.disabled = !state.sims3Sources.dccacheAvailable;

  setPathLabel(el.filePath, state.selectedFile);
  setPathLabel(el.modsPath, state.modsFolder);
  setStatusLabel(el.downloadsPath, sourceCountText(selectedSourceCount()));

  const busy = state.isVerifying || state.isZipping;
  const canVerify = !!state.selectedFile && (!!state.modsFolder || hasUsableSims3Source());
  const canExport = state.selectedItems.length > 0;

  el.verifyBtn.disabled = busy || !canVerify;
  el.exportBtn.disabled = busy || !canExport;
  el.zipBtn.disabled = busy || !canExport;
  el.ccLinksBtn.disabled = busy || state.selectedItems.length === 0;
  el.pickFileBtn.disabled = busy;
  el.pickModsBtn.disabled = busy;
  el.pickSims3PackBtn.disabled = busy;
  el.clearBtn.disabled = busy;

  const hasVerificationResult = state.foundItems.length > 0 || !!state.verifyStats;
  el.emptyState.classList.toggle("hidden", busy || hasVerificationResult);
  el.progressState.classList.add("hidden");
  syncOperationProgress(busy);
  el.resultsState.classList.toggle("hidden", busy || !hasVerificationResult);

  const currentProgress = state.isZipping ? state.zipProgress : state.verifyProgress;
  el.progressBar.style.width = `${currentProgress}%`;
  el.progressValue.textContent = `${currentProgress}%`;
  renderScanCount();

  const visibleItems = getVisibleFoundItems();
  const visibleCountLabel = visibleItems.length === state.foundItems.length
    ? String(state.foundItems.length)
    : `${visibleItems.length}/${state.foundItems.length}`;

  if (false) {
    const stats = state.verifyStats;
    const missing = Array.isArray(stats.missingKeys) ? stats.missingKeys.length : 0;
    const contextParts = [];
    if (stats.simContexts) contextParts.push(`${stats.simContexts} ${t("simsDetected")}`);
    if (stats.worldContexts) contextParts.push(`${stats.worldContexts} ${t("worldsDetected")}`);
    const contexts = contextParts.length ? ` · ${contextParts.join(" · ")}` : "";
    const suppressed = stats.suppressedCandidates
      ? ` · ${stats.suppressedCandidates} ${t("suppressedCandidates")}`
      : "";
    el.resultsSummary.textContent =
      `${visibleCountLabel} ${t("found")} ` +
      `· ${stats.matchedKeys}/${stats.referencedKeys} ${t("references")} ` +
      `· ${missing} ${t("notFound")}${suppressed}${contexts}`;
    el.resultsSummary.title = missing ? stats.missingKeys.join("\n") : "";
    if (el.missingKeysDetails && el.missingKeysSummary && el.missingKeysList) {
      el.missingKeysDetails.classList.toggle("hidden", missing === 0);
      el.missingKeysSummary.textContent = `${t("missingTgis")} (${missing})`;
      el.missingKeysList.textContent = missing ? stats.missingKeys.join("\n") : "";
      if (!missing) el.missingKeysDetails.open = false;
    }
  } else {
    el.resultsSummary.textContent = `${visibleCountLabel} ${t("found")}`;
    el.resultsSummary.title = "";
    if (el.missingKeysDetails) {
      el.missingKeysDetails.classList.add("hidden");
      el.missingKeysDetails.open = false;
    }
    if (el.missingKeysList) el.missingKeysList.textContent = "";
  }
  renderContentFilter();
  renderList();
  renderPreview();
  renderLibrary();
  renderSaves();
  renderAuxResults();
  renderCcLinks();
  syncAnalysisResultsModal();
  for (const [node, scrollTop, scrollLeft] of scrollPositions) {
    node.scrollTop = scrollTop;
    node.scrollLeft = scrollLeft;
  }
}

function setPathLabel(node, value) {
  node.textContent = value || "";
  node.classList.toggle("hidden", !value);
}

function setStatusLabel(node, value) {
  node.textContent = value;
  node.classList.remove("hidden");
}

function renderList() {
  el.packageList.innerHTML = "";
  const visible = getVisibleFoundItems();

  for (const item of visible) {
    const row = document.createElement("div");
    row.className = "package-row" + (state.previewItem?.id === item.id ? " active" : "");

    const checkboxWrap = document.createElement("label");
    checkboxWrap.style.display = "flex";
    checkboxWrap.style.justifyContent = "center";

    const checkbox = document.createElement("input");
    checkbox.type = "checkbox";
    checkbox.checked = state.selectedItems.includes(item.id);
    checkbox.addEventListener("click", (event) => handleSelectionClick(item.id, event));
    checkboxWrap.appendChild(checkbox);

    const button = document.createElement("button");
    button.className = "package-main";
    button.title = item.path;
    const category = primaryContentCategory(item);
    const categoryLabel = category ? filterLabel(category) : "";
    const usageLabel = String(item.usageLabel || "").trim();
    button.innerHTML = '<div class="package-name"></div><div class="package-usage"></div>';
    button.querySelector(".package-name").textContent = item.name;
    const usageNode = button.querySelector(".package-usage");
    usageNode.textContent = usageLabel;
    usageNode.classList.toggle("hidden", !usageLabel);
    button.addEventListener("click", () => loadPreview(item));

    // The CC type goes in the right-hand "Category" column (not the source
    // folder); nothing about the containing folder is shown.
    const categoryNode = document.createElement("span");
    categoryNode.className = "package-category";
    categoryNode.textContent = categoryLabel;
    categoryNode.title = categoryLabel;

    row.append(checkboxWrap, button, categoryNode);
    el.packageList.appendChild(row);
  }
}

function renderPreview() {
  const canRevealPreview = !!state.previewItem?.path;

  el.previewCard?.classList.toggle("clickable", canRevealPreview);
  if (el.previewCard) {
    el.previewCard.tabIndex = canRevealPreview ? 0 : -1;
    el.previewCard.setAttribute("role", canRevealPreview ? "button" : "presentation");
    el.previewCard.setAttribute("aria-disabled", String(!canRevealPreview));
    el.previewCard.title = canRevealPreview ? state.previewItem.path : "";
  }

  if (!state.previewItem) {
    el.previewThumb.src = noPreviewImage;
    el.previewThumb.classList.remove("hidden");
    el.previewEmpty.classList.add("hidden");
    el.previewName.textContent = "";
    if (el.previewMeta) el.previewMeta.textContent = "";
    el.previewPath.textContent = "";
    return;
  }

  if (state.previewItem.thumbBase64) {
    el.previewThumb.src = `data:image/png;base64,${state.previewItem.thumbBase64}`;
  } else {
    el.previewThumb.src = noPreviewImage;
  }

  el.previewThumb.classList.remove("hidden");
  el.previewEmpty.classList.add("hidden");
  el.previewName.textContent = state.previewItem.name;
  const sourceItem = state.foundItems.find((item) => item.id === state.previewItem.id);
  const firstKey = String(sourceItem?.selectedKeys?.[0] || "").split("||")[0];
  const keyParts = firstKey.split("-");
  const instance = keyParts.length >= 3 ? keyParts[2] : "";
  const category = sourceItem ? primaryContentCategory(sourceItem) : null;
  const meta = [];
  if (category) meta.push(`${t("categoryLabel")}: ${filterLabel(category)}`);
  if (sourceItem?.sourceType) meta.push(`${t("sourceLabel")}: ${sourceItem.sourceType}`);
  if (sourceItem?.usageLabel) meta.push(sourceItem.usageLabel);
  if (instance) meta.push(`${t("instanceLabel")}: ${instance}`);
  if (firstKey) meta.push(`${t("tgiLabel")}: ${firstKey}`);
  if (el.previewMeta) el.previewMeta.textContent = meta.join("\n");
  el.previewPath.textContent = sourceItem?.containerPath || state.previewItem.path;
}

function normalizedCcLinksUrl(value) {
  return String(value || "").trim().replace(/\/+$/, "").toLowerCase();
}

function ccLinksUrlConflict(row) {
  const url = normalizedCcLinksUrl(row?.url);
  if (!url || state.ccLinks.allowedSharedUrls.has(url)) return false;
  const creators = new Set(
    state.ccLinks.rows
      .filter((item) => normalizedCcLinksUrl(item?.url) === url)
      .map((item) => String(item?.creator || "").trim().toLowerCase())
      .filter(Boolean),
  );
  return creators.size > 1;
}

function ccLinksCreatorProfileByCreator(value) {
  const key = String(value || "").trim().toLowerCase();
  if (!key) return null;
  return state.ccLinks.creatorProfiles.find(
    (profile) => String(profile?.creator || "").trim().toLowerCase() === key,
  ) || null;
}

function ccLinksCreatorProfileByHandle(value) {
  const key = String(value || "").trim().replace(/^@+/, "").toLowerCase();
  if (!key) return null;
  return state.ccLinks.creatorProfiles.find(
    (profile) => String(profile?.tumblrHandle || "").trim().replace(/^@+/, "").toLowerCase() === key,
  ) || null;
}

function ccLinksCounts() {
  return {
    matched: state.ccLinks.rows.filter((row) => row.status === "matched").length,
    possible: state.ccLinks.rows.filter((row) => row.status === "possible").length,
    missing: state.ccLinks.rows.filter((row) => row.status === "missing").length,
  };
}

function maybeResolveManualCcLink(row) {
  if (row.status !== "missing") return false;
  const creator = String(row.creator || "").trim();
  const fileName = String(row.catalogFileName || row.detectedName || "").trim();
  const url = String(row.url || "").trim();
  if (!creator || !fileName || !url) return false;

  row.creator = creator;
  row.catalogFileName = fileName;
  row.url = url;
  row.status = "matched";
  row.score = 1;
  row.alternatives = [];
  return true;
}

function ccLinksMasterExtension() {
  const file = String(state.ccLinks.masterFile || "").trim();
  const name = file.split(/[\\/]/).pop() || "";
  const dot = name.lastIndexOf(".");
  return dot >= 0 ? name.slice(dot + 1).toLowerCase() : "";
}

function ccLinksMasterWritable() {
  return ["csv", "xlsx"].includes(ccLinksMasterExtension());
}

function markCcLinksDirty(row) {
  if (!row || row.status !== "matched") {
    render();
    return;
  }

  row._dirty = true;
  state.ccLinks.isDirty = state.ccLinks.rows.some(
    (item) => item?._dirty && item.status === "matched",
  );
  render();

  if (state.ccLinks.autoSave && ccLinksMasterWritable()) {
    clearTimeout(ccLinksAutosaveTimer);
    ccLinksAutosaveTimer = setTimeout(() => saveCcCatalog(true), 450);
  }
}

function renderCcLinks() {
  if (!el.ccLinksPage) return;

  el.ccLinksBackLabel.textContent = t("ccLinksBack");
  el.ccLinksTitle.textContent = t("ccLinksTitle");
  el.ccLinksSubtitle.textContent = state.ccLinks.masterEntries
    ? `${t("ccLinksSubtitle")} · ${state.ccLinks.masterEntries} ${t("ccLinksMasterEntries")}`
    : t("ccLinksSubtitle");
  el.ccLinksMasterLabel.textContent = t("ccLinksMaster");
  el.ccLinksPickMasterBtn.textContent = t("ccLinksChooseMaster");
  const masterWritable = ccLinksMasterWritable();
  if (el.ccLinksSaveMasterBtn) {
    el.ccLinksSaveMasterBtn.textContent = state.ccLinks.isSaving
      ? t("ccLinksSavingMaster")
      : t("ccLinksSaveMaster");
    el.ccLinksSaveMasterBtn.disabled =
      !masterWritable ||
      !state.ccLinks.masterFile ||
      !state.ccLinks.rows.length ||
      !state.ccLinks.isDirty ||
      state.ccLinks.isSaving ||
      state.ccLinks.isLoading;
    el.ccLinksSaveMasterBtn.title = masterWritable ? t("ccLinksSaveMaster") : t("ccLinksReadOnlyMaster");
  }
  el.ccLinksMasterPath.textContent = state.ccLinks.masterFile || "";
  el.ccLinksMasterPath.classList.toggle("hidden", !state.ccLinks.masterFile);
  el.ccLinksMasterHint.textContent = t("ccLinksMasterHint");
  if (el.ccLinksAutosave) {
    el.ccLinksAutosave.checked = !!state.ccLinks.autoSave;
    el.ccLinksAutosave.disabled = !masterWritable || state.ccLinks.isSaving || state.ccLinks.isLoading;
  }
  if (el.ccLinksAutosaveLabel) el.ccLinksAutosaveLabel.textContent = t("ccLinksAutosave");
  el.ccLinksMatchedLabel.textContent = t("ccLinksMatched");
  el.ccLinksPossibleLabel.textContent = t("ccLinksPossible");
  el.ccLinksMissingLabel.textContent = t("ccLinksMissing");
  el.ccLinksCreatorHeader.textContent = t("ccLinksCreator");
  el.ccLinksItemHeader.textContent = t("ccLinksItem");
  el.ccLinksUrlHeader.textContent = t("ccLinksUrl");
  el.ccLinksUsedHeader.textContent = t("ccLinksUsedBy");

  if (el.ccLinksStandardLabel) el.ccLinksStandardLabel.textContent = t("ccLinksExportStandard");
  if (el.ccLinksCompactLabel) el.ccLinksCompactLabel.textContent = t("ccLinksExportCompact");
  if (el.ccLinksExportHelp) {
    el.ccLinksExportHelp.title = t("ccLinksExportHelp");
    el.ccLinksExportHelp.dataset.tooltip = t("ccLinksExportHelp");
  }
  if (el.ccLinksStandardMode) el.ccLinksStandardMode.checked = state.ccLinks.exportMode !== "compact";
  if (el.ccLinksCompactMode) el.ccLinksCompactMode.checked = state.ccLinks.exportMode === "compact";
  const exportHealth = summarizeCcLinksRows(state.ccLinks.rows, state.ccLinks.exportMode);
  if (el.ccLinksExportSummary) {
    el.ccLinksExportSummary.textContent =
      `${t("ccLinksReadyForExport")}: ${exportHealth.ready} · ${t("ccLinksPendingForExport")}: ${exportHealth.pending}`;
    el.ccLinksExportSummary.classList.toggle("hidden", state.ccLinks.rows.length === 0);
  }

  const counts = ccLinksCounts();
  el.ccLinksMatchedCount.textContent = String(counts.matched);
  el.ccLinksPossibleCount.textContent = String(counts.possible);
  el.ccLinksMissingCount.textContent = String(counts.missing);
  el.ccLinksStandardMode?.addEventListener("change", (event) => {
    if (!event.currentTarget.checked) return;
    state.ccLinks.exportMode = "standard";
    localStorage.setItem("veigaS3ccPacker.ccLinksExportMode", "standard");
    render();
  });
  el.ccLinksCompactMode?.addEventListener("change", (event) => {
    if (!event.currentTarget.checked) return;
    state.ccLinks.exportMode = "compact";
    localStorage.setItem("veigaS3ccPacker.ccLinksExportMode", "compact");
    render();
  });
  el.ccLinksFilterButtons.forEach((button) => {
    button.classList.toggle("active", button.dataset.ccFilter === state.ccLinks.filter);
  });

  el.ccLinksLoading.textContent = t("ccLinksLoading");
  el.ccLinksLoading.classList.toggle("hidden", !state.ccLinks.isLoading);
  const showEmpty = !state.ccLinks.isLoading && state.ccLinks.rows.length === 0;
  el.ccLinksEmpty.textContent = t("ccLinksEmpty");
  el.ccLinksEmpty.classList.toggle("hidden", !showEmpty);
  el.ccLinksResults.classList.toggle("hidden", state.ccLinks.isLoading || state.ccLinks.rows.length === 0);

  const canExportLinks = state.ccLinks.rows.length > 0 && !state.ccLinks.isLoading;
  el.ccLinksExportButtons.forEach((button) => {
    button.disabled = !canExportLinks;
  });

  if (state.ccLinks.isLoading || state.ccLinks.rows.length === 0) {
    el.ccLinksList.innerHTML = "";
    return;
  }

  renderCcLinksRows();
}

function renderCcLinksRows() {
  el.ccLinksList.innerHTML = "";

  document.querySelector("#cc-links-creator-suggestions")?.remove();
  document.querySelector("#cc-links-handle-suggestions")?.remove();
  const creatorList = document.createElement("datalist");
  creatorList.id = "cc-links-creator-suggestions";
  const handleList = document.createElement("datalist");
  handleList.id = "cc-links-handle-suggestions";
  const creators = new Set();
  const handles = new Set();
  for (const profile of state.ccLinks.creatorProfiles) {
    const creator = String(profile?.creator || "").trim();
    const handle = String(profile?.tumblrHandle || "").trim().replace(/^@+/, "");
    if (creator && !creators.has(creator.toLowerCase())) {
      creators.add(creator.toLowerCase());
      const option = document.createElement("option");
      option.value = creator;
      creatorList.appendChild(option);
    }
    if (handle && !handles.has(handle.toLowerCase())) {
      handles.add(handle.toLowerCase());
      const option = document.createElement("option");
      option.value = `@${handle}`;
      handleList.appendChild(option);
    }
  }
  document.body.append(creatorList, handleList);
  const rows = state.ccLinks.rows.filter((row) => row.status === state.ccLinks.filter);

  if (!rows.length) {
    const empty = document.createElement("div");
    empty.className = "cc-links-tab-empty";
    empty.textContent = "—";
    el.ccLinksList.appendChild(empty);
    return;
  }

  for (const row of rows) {
    const item = document.createElement("div");
    item.className = `cc-link-row status-${row.status}`;

    const creatorCell = document.createElement("div");
    const creatorInput = document.createElement("input");
    creatorInput.className = "cc-link-input";
    creatorInput.value = row.creator || "";
    creatorInput.placeholder = t("ccLinksCreator");
    creatorInput.setAttribute("list", "cc-links-creator-suggestions");
    creatorInput.addEventListener("change", (event) => {
      row.creator = event.currentTarget.value.trim();
      const profile = ccLinksCreatorProfileByCreator(row.creator);
      if (profile?.tumblrHandle && !String(row.tumblrHandle || "").trim()) {
        row.tumblrHandle = String(profile.tumblrHandle).replace(/^@+/, "");
      }
      maybeResolveManualCcLink(row);
      markCcLinksDirty(row);
    });
    creatorCell.appendChild(creatorInput);

    const tumblrInput = document.createElement("input");
    tumblrInput.className = "cc-link-input cc-link-handle-input";
    tumblrInput.value = row.tumblrHandle ? `@${String(row.tumblrHandle).replace(/^@+/, "")}` : "";
    tumblrInput.placeholder = t("ccLinksTumblrHandle");
    tumblrInput.setAttribute("list", "cc-links-handle-suggestions");
    tumblrInput.addEventListener("change", (event) => {
      row.tumblrHandle = event.currentTarget.value.trim().replace(/^@+/, "");
      const profile = ccLinksCreatorProfileByHandle(row.tumblrHandle);
      if (profile?.creator && !String(row.creator || "").trim()) {
        row.creator = profile.creator;
      }
      markCcLinksDirty(row);
    });
    creatorCell.appendChild(tumblrInput);

    const itemCell = document.createElement("div");
    const detected = document.createElement("div");
    detected.className = "cc-link-detected";
    detected.textContent = row.detectedName;
    detected.title = row.outputFileName || row.detectedName;
    itemCell.appendChild(detected);

    if (row._previewOpen) {
      const previewWrap = document.createElement("div");
      previewWrap.className = "cc-link-inline-preview";
      const previewImage = document.createElement("img");
      previewImage.alt = row.detectedName || "";
      previewImage.src = row._previewBase64
        ? `data:image/png;base64,${row._previewBase64}`
        : noPreviewImage;
      previewWrap.appendChild(previewImage);
      itemCell.appendChild(previewWrap);
    }

    if (row.status === "possible" && Array.isArray(row.alternatives) && row.alternatives.length) {
      const select = document.createElement("select");
      select.className = "cc-link-select";
      row.alternatives.forEach((candidate, index) => {
        const option = document.createElement("option");
        option.value = String(index);
        option.textContent = `${candidate.creator || "?"} — ${candidate.fileName} (${Math.round(candidate.score * 100)}%)`;
        select.appendChild(option);
      });
      itemCell.appendChild(select);

      const confirm = document.createElement("button");
      confirm.className = "mini-btn";
      confirm.type = "button";
      confirm.textContent = t("ccLinksUseMatch");
      confirm.addEventListener("click", () => {
        const candidate = row.alternatives[Number(select.value) || 0];
        if (!candidate) return;
        row.creator = candidate.creator || "";
        row.catalogFileName = candidate.fileName || row.detectedName;
        row.url = candidate.url || "";
        row.tumblrHandle = candidate.tumblrHandle || "";
        row.type = candidate.type || "";
        row.resourceType = candidate.resourceType || "";
        row.instance = candidate.instance || "";
        row.tgi = candidate.tgi || "";
        row.catalogRow = candidate.catalogRow ?? null;
        row.score = candidate.score || 0;
        row.status = "matched";
        markCcLinksDirty(row);
      });
      itemCell.appendChild(confirm);
    } else {
      const catalogName = document.createElement("input");
      catalogName.className = "cc-link-input cc-link-name-input";
      catalogName.value = row.catalogFileName || row.detectedName;
      catalogName.addEventListener("change", (event) => {
        row.catalogFileName = event.currentTarget.value.trim();
        maybeResolveManualCcLink(row);
        markCcLinksDirty(row);
      });
      itemCell.appendChild(catalogName);
    }

    const typeInput = document.createElement("input");
    typeInput.className = "cc-link-input cc-link-type-input";
    typeInput.value = row.type || "";
    typeInput.placeholder = t("ccLinksType");
    typeInput.addEventListener("change", (event) => {
      row.type = event.currentTarget.value.trim();
      markCcLinksDirty(row);
    });
    itemCell.appendChild(typeInput);

    const urlCell = document.createElement("div");
    const urlInput = document.createElement("input");
    urlInput.className = "cc-link-input";
    urlInput.value = row.url || "";
    urlInput.placeholder = t("ccLinksNoUrl");
    urlInput.addEventListener("change", (event) => {
      row.url = event.currentTarget.value.trim();
      maybeResolveManualCcLink(row);
      markCcLinksDirty(row);
    });
    urlCell.appendChild(urlInput);
    if (ccLinksUrlConflict(row)) {
      const warning = document.createElement("div");
      warning.className = "cc-link-url-warning";
      const warningText = document.createElement("span");
      warningText.textContent = t("ccLinksSharedUrlWarning");
      const allow = document.createElement("button");
      allow.type = "button";
      allow.className = "mini-btn";
      allow.textContent = t("ccLinksMarkCollab");
      allow.addEventListener("click", () => {
        const normalized = normalizedCcLinksUrl(row.url);
        if (normalized) state.ccLinks.allowedSharedUrls.add(normalized);
        render();
      });
      warning.append(warningText, allow);
      urlCell.appendChild(warning);
    }

    const usedCell = document.createElement("div");
    usedCell.className = "cc-link-used";
    usedCell.textContent = Array.isArray(row.usedBy) && row.usedBy.length ? row.usedBy.join(", ") : "—";

    const actionCell = document.createElement("div");

    const preview = document.createElement("button");
    preview.className = "mini-btn";
    preview.type = "button";
    preview.innerHTML = '<i class="fa-regular fa-image" aria-hidden="true"></i>';
    preview.title = t("ccLinksPreview");
    preview.addEventListener("click", async () => {
      if (row._previewOpen) {
        row._previewOpen = false;
        render();
        return;
      }

      const sourceItem = state.foundItems.find((candidate) => candidate.id === row.id);
      if (!sourceItem) return;
      try {
        const result = await invoke("get_package_preview", { payload: { item: sourceItem, rootHint: preferredSims3RootHint() } });
        row._previewBase64 = result?.thumbBase64 || "";
        row._previewOpen = true;
        render();
      } catch (error) {
        console.error(error);
      }
    });
    actionCell.appendChild(preview);

    if (!state.ccLinks.autoSave && row._dirty && row.status === "matched" && ccLinksMasterWritable()) {
      const saveRow = document.createElement("button");
      saveRow.className = "mini-btn";
      saveRow.type = "button";
      saveRow.innerHTML = '<i class="fa-solid fa-floppy-disk" aria-hidden="true"></i>';
      saveRow.title = t("ccLinksSaveRow");
      saveRow.addEventListener("click", () => saveCcCatalog(false, row));
      actionCell.appendChild(saveRow);
    }

    const search = document.createElement("button");
    search.className = "mini-btn";
    search.type = "button";
    search.innerHTML = '<i class="fa-solid fa-magnifying-glass" aria-hidden="true"></i>';
    search.title = t("ccLinksSearchGoogle");
    search.addEventListener("click", async () => {
      const query = [row.creator, row.detectedName].filter(Boolean).join(" ");
      try {
        await openUrl(`https://www.google.com/search?q=${encodeURIComponent(query)}`);
      } catch (error) {
        console.error(error);
      }
    });
    actionCell.appendChild(search);

    item.append(creatorCell, itemCell, urlCell, usedCell, actionCell);
    el.ccLinksList.appendChild(item);
  }
}

async function openCcLinksPage() {
  if (!state.selectedItems.length) return;

  const signature = [...state.selectedItems].sort().join("|");
  const sameSelection =
    signature &&
    signature === state.ccLinks.sourceSignature &&
    state.ccLinks.rows.length > 0;

  state.currentPage = "cc-links";
  if (sameSelection) {
    render();
    return;
  }

  state.ccLinks.sourceSignature = signature;
  state.ccLinks.rows = [];
  state.ccLinks.masterEntries = 0;
  state.ccLinks.creatorProfiles = [];
  state.ccLinks.allowedSharedUrls = new Set();
  state.ccLinks.filter = "matched";
  render();
  if (state.ccLinks.masterFile) {
    await loadCcCatalog();
  }
}

function closeCcLinksPage() {
  state.currentPage = "packer";
  render();
}

async function pickCcLinksMaster() {
  const result = await open({
    multiple: false,
    filters: [{ name: "Spreadsheet", extensions: ["csv", "xlsx", "xls", "xlsb", "ods"] }],
  });
  if (typeof result !== "string") return;

  state.ccLinks.masterFile = result;
  state.ccLinks.isDirty = false;
  state.ccLinks.sourceSignature = [...state.selectedItems].sort().join("|");
  localStorage.setItem("veigaS3ccPacker.ccLinksMasterFile", result);
  await loadCcCatalog();
}

async function loadCcCatalog() {
  if (!state.ccLinks.masterFile || !state.selectedItems.length) return;
  state.ccLinks.isLoading = true;
  state.ccLinks.rows = [];
  state.ccLinks.masterEntries = 0;
  render();

  try {
    const result = await invoke("match_cc_catalog", {
      payload: {
        masterFile: state.ccLinks.masterFile,
        items: currentSelectedItems(),
      },
    });
    state.ccLinks.rows = result.rows || [];
    if (typeof el !== "undefined" && el.ccLinksList) el.ccLinksList.scrollTop = 0;
    state.ccLinks.masterEntries = Number(result.masterEntries || 0);
    state.ccLinks.creatorProfiles = Array.isArray(result.creatorProfiles) ? result.creatorProfiles : [];
    state.ccLinks.isDirty = false;
    const counts = ccLinksCounts();
    state.ccLinks.filter = counts.matched ? "matched" : counts.possible ? "possible" : "missing";
  } catch (error) {
    console.error(error);
    await showError(`${t("ccLinksTitle")}\n${String(error)}`);
  } finally {
    state.ccLinks.isLoading = false;
    render();
  }
}

async function saveCcCatalog(silent = false, onlyRow = null) {
  if (
    !state.ccLinks.masterFile ||
    !ccLinksMasterWritable() ||
    !state.ccLinks.rows.length ||
    !state.ccLinks.isDirty ||
    state.ccLinks.isSaving
  ) return;

  const rowsToSave = state.ccLinks.rows.filter(
    (row) => row?._dirty && row.status === "matched" && (!onlyRow || row === onlyRow),
  );
  if (!rowsToSave.length) return;

  const pendingRows = onlyRow
    ? state.ccLinks.rows
        .filter((row) => row !== onlyRow && row?._dirty)
        .map((row) => ({ ...row, _dirty: true }))
    : [];

  state.ccLinks.isSaving = true;
  render();
  try {
    const result = await invoke("save_cc_catalog", {
      payload: {
        masterFile: state.ccLinks.masterFile,
        rows: rowsToSave,
      },
    });

    rowsToSave.forEach((row) => {
      delete row._dirty;
    });
    state.ccLinks.isDirty = state.ccLinks.rows.some(
      (row) => row?._dirty && row.status === "matched",
    );

    await loadCcCatalog();

    if (onlyRow && pendingRows.length) {
      for (const pending of pendingRows) {
        const current = state.ccLinks.rows.find((row) => row.id === pending.id);
        if (current) Object.assign(current, pending, { _dirty: true });
      }
      state.ccLinks.isDirty = state.ccLinks.rows.some(
        (row) => row?._dirty && row.status === "matched",
      );
    }

    const details = [
      t("ccLinksSavedMaster"),
      `${t("ccLinksUpdated")}: ${Number(result?.updated || 0)}`,
      `${t("ccLinksAdded")}: ${Number(result?.added || 0)}`,
      result?.backupPath ? `${t("ccLinksBackup")}: ${result.backupPath}` : "",
    ].filter(Boolean).join("\n");
    if (!silent) await showSuccess(details);
  } catch (error) {
    console.error(error);
    await showError(`${t("ccLinksSaveMaster")}\n${String(error)}`);
  } finally {
    state.ccLinks.isSaving = false;
    render();
  }
}

function ccLinksFormatInfo(format) {
  const map = {
    xlsx: { extension: "xlsx", label: "XLSX", suffix: "" },
    csv: { extension: "csv", label: "CSV", suffix: "" },
    txt: { extension: "txt", label: "Text", suffix: "" },
    tumblr: { extension: "txt", label: "Tumblr", suffix: " - Tumblr" },
    mts: { extension: "txt", label: "Mod The Sims", suffix: " - Mod The Sims" },
    simblr: { extension: "txt", label: "Simblr.cc", suffix: " - Simblr" },
    blogspot: { extension: "txt", label: "Blogspot", suffix: " - Blogspot" },
    md: { extension: "md", label: "Markdown", suffix: "" },
    html: { extension: "html", label: "HTML", suffix: "" },
  };
  return map[format] || null;
}

function ccLinksOutputBaseName() {
  const raw = String(state.selectedFile || "CC Links").split(/[\\/]/).pop() || "CC Links";
  const lower = raw.toLowerCase();
  const base = lower.endsWith(".sims3.backup")
    ? raw.slice(0, -".sims3.backup".length)
    : raw.replace(/\.[^.]+$/, "");
  return (base || "CC Links").replace(/[<>:"/\\|?*]/g, "_");
}

function joinDialogPath(folder, fileName) {
  if (!folder) return fileName;
  const separator = folder.includes("\\") ? "\\" : "/";
  return `${folder.replace(/[\\/]+$/, "")}${separator}${fileName}`;
}

function parentFolder(path) {
  const value = String(path || "");
  const index = Math.max(value.lastIndexOf("\\"), value.lastIndexOf("/"));
  return index > 0 ? value.slice(0, index) : "";
}

async function exportCcLinks(format) {
  if (!state.ccLinks.rows.length) return;
  const info = ccLinksFormatInfo(format);
  if (!info) return;

  const mode = state.ccLinks.exportMode === "compact" ? "compact" : "standard";
  const lastFolder = localStorage.getItem(STORAGE_KEYS.ccLinksExportFolder)
    || state.destinationFolder
    || "";
  const modeSuffix = mode === "compact" ? " - Compact" : "";
  const defaultName = `${ccLinksOutputBaseName()} - CC Links${modeSuffix}${info.suffix}.${info.extension}`;
  const outputFile = await save({
    title: t("ccLinksSaveDialog"),
    defaultPath: joinDialogPath(lastFolder, defaultName),
    filters: [{ name: info.label, extensions: [info.extension] }],
  });
  if (typeof outputFile !== "string" || !outputFile) return;

  try {
    const result = await invoke("export_cc_links", {
      payload: buildCcLinksExportPayload({
        outputFile,
        masterFile: state.ccLinks.masterFile,
        inputFile: state.selectedFile,
        format,
        exportMode: mode,
        rows: state.ccLinks.rows,
        language: state.lang,
      }),
    });
    if (result?.path) {
      const folder = parentFolder(result.path) || parentFolder(outputFile);
      if (folder) localStorage.setItem(STORAGE_KEYS.ccLinksExportFolder, folder);
      await revealItemInDir(result.path);
      const details = [
        t("ccLinksExportSuccess"),
        `${t("ccLinksExportedValid")}: ${Number(result.exportedItems || 0)}`,
        result.missingPath
          ? `${t("ccLinksMissingGenerated")}: ${Number(result.missingItems || 0)}\n${result.missingPath}`
          : t("ccLinksNoMissing"),
      ].filter(Boolean).join("\n");
      await showSuccess(details);
    }
  } catch (error) {
    console.error(error);
    await showError(`${t("ccLinksTitle")}\n${String(error)}`);
  }
}

function toggleItem(id) {
  if (state.selectedItems.includes(id)) {
    state.selectedItems = state.selectedItems.filter((itemId) => itemId !== id);
  } else {
    state.selectedItems = [...state.selectedItems, id];
  }
  render();
}

function rememberedFolder(key, currentValue = "") {
  return currentValue || localStorage.getItem(key) || undefined;
}

function rememberExportFolder(path) {
  if (typeof path !== "string" || !path) return;
  state.destinationFolder = path;
  localStorage.setItem(STORAGE_KEYS.exportFolder, path);
}

function renderPreservingAnalysisScroll(owner = state.analysisOwner) {
  const scrollNode = owner === "library"
    ? el.libraryGrid
    : owner === "save"
      ? el.saveList
      : null;
  const scrollTop = scrollNode?.scrollTop ?? null;
  render();
  if (scrollNode && scrollTop !== null) scrollNode.scrollTop = scrollTop;
}

function scanCountLocale() {
  const code = (document.getElementById("lang-current-code")?.textContent || "en")
    .trim()
    .toLowerCase();
  return code === "pt" ? "pt-BR" : code === "es" ? "es-ES" : "en-US";
}

// Running "X / Y" package count during a scan, like S3CC Manager.
function renderScanCount() {
  if (!el.progressCount) return;
  const total = state.isZipping ? 0 : Number(state.verifyTotal || 0);
  const processed = Math.min(Number(state.verifyProcessed || 0), total || Number.MAX_SAFE_INTEGER);
  if (total > 0) {
    const locale = scanCountLocale();
    el.progressCount.textContent = `${processed.toLocaleString(locale)} / ${total.toLocaleString(locale)}`;
    el.progressCount.classList.remove("hidden");
  } else {
    el.progressCount.textContent = "";
    el.progressCount.classList.add("hidden");
  }
}

function updateProgressUi(progress, message) {
  const value = Math.max(0, Math.min(100, Number(progress) || 0));
  el.progressBar.style.width = `${value}%`;
  el.progressValue.textContent = `${value}%`;
  if (message) el.progressMessage.textContent = message;
  renderScanCount();
  syncOperationProgress();
}

async function revealLibrarySelection() {
  const item = state.library.items.find((candidate) => candidate.id === state.library.selectedId);
  if (!item?.path) return;

  try {
    await revealItemInDir(item.path);
  } catch (error) {
    console.error(error);
  }
}

async function validateAndSetInput(path) {
  if (typeof path !== "string" || !path) return false;
  try {
    const result = await invoke("validate_standard_input", { path });
    state.selectedFile = result.path;
    state.organizeByUsage = result.kind === "save";
    clearResults(false);
    render();
    return true;
  } catch (error) {
    await showWarning(String(error));
    return false;
  }
}

async function pickInputFile() {
  closeMenus();
  const chooseFolder = await showConfirm(t("chooseInputPrompt"), {
    variant: "file-folder-choice",
    okText: t("chooseInputFolder"),
    cancelText: t("chooseInputFile"),
    dismissValue: null,
    escapeValue: null,
  });

  if (chooseFolder === null) {
    state.currentPage = "packer";
    state.mainTab = "standard";
    render();
    return;
  }

  const result = chooseFolder
    ? await open({ directory: true, multiple: false })
    : await open({
        multiple: false,
        filters: [{ name: "Sims 3", extensions: ["sim", "package", "sims3pack"] }],
      });
  if (typeof result === "string") await validateAndSetInput(result);
}

async function pickModsFolder() {
  closeMenus();
  const result = await open({
    directory: true,
    multiple: false,
    defaultPath: rememberedFolder(STORAGE_KEYS.modsFolder, state.modsFolder),
  });

  if (typeof result === "string") {
    state.modsFolder = result;
    localStorage.setItem(STORAGE_KEYS.modsFolder, result);
    state.library.loaded = false;
    state.saves.loaded = false;
    void initializeSims3Sources();
    render();
  }
}

async function pickDestinationFolder() {
  closeMenus();
  const result = await open({
    directory: true,
    multiple: false,
    defaultPath: rememberedFolder(STORAGE_KEYS.exportFolder, state.destinationFolder),
  });

  if (typeof result === "string") {
    state.destinationFolder = result;
    render();
  }
}

async function initializeSims3Sources() {
  try {
    const result = await invoke("detect_sims3_sources", { rootHint: preferredSims3RootHint() });
    state.sims3Sources = {
      rootFolder: result.rootFolder || "",
      downloadsFolder: result.downloadsFolder || "",
      dcbackupFolder: result.dcbackupFolder || "",
      dccacheFolder: result.dccacheFolder || "",
      downloadsAvailable: !!result.downloadsAvailable,
      dcbackupAvailable: !!result.dcbackupAvailable,
      dccacheAvailable: !!result.dccacheAvailable,
      message: result.message || "",
    };
    state.sims3Enabled = {
      downloads: false,
      dcbackup: false,
      dccache: false,
    };
  } catch (error) {
    console.error(error);
  } finally {
    render();
  }
}

function setSims3SourceEnabled(key, enabled) {
  if (!state.sims3Sources[`${key}Available`]) return;
  state.sims3Enabled[key] = enabled;
  render();
}

async function verify(options = {}) {
  const owner = options.owner || "standard";
  const inputFile = options.inputFile || state.selectedFile;
  const autoSources = !!options.autoSources;
  const autoMods = state.sims3Sources.rootFolder
    ? `${state.sims3Sources.rootFolder.replace(/[\\/]+$/, "")}/Mods`
    : "";
  const modsFolder = autoSources ? autoMods : state.modsFolder;
  const downloadsEnabled = autoSources ? state.sims3Sources.downloadsAvailable : state.sims3Enabled.downloads;
  const dcbackupEnabled = autoSources ? state.sims3Sources.dcbackupAvailable : state.sims3Enabled.dcbackup;
  const dccacheEnabled = autoSources ? state.sims3Sources.dccacheAvailable : state.sims3Enabled.dccache;
  if (!inputFile || (!modsFolder && !downloadsEnabled && !dcbackupEnabled && !dccacheEnabled)) return;
  if (owner !== state.analysisOwner) {
    storeAnalysisSession(state.analysisOwner);
    restoreAnalysisSession(owner);
  }
  state.analysisOwner = owner;

  state.selectedFile = inputFile;
  state.isVerifying = true;
  state.operationCancelRequested = false;
  state.verifyProgress = 0;
  state.verifyMessage = "";
  state.verifyProcessed = 0;
  state.verifyTotal = 0;
  state.isZipping = false;
  state.zipProgress = 0;
  state.zipMessage = "";
  state.foundItems = [];
  state.selectedItems = initialSelectedItems();
  state.search = "";
  state.activeContentFilter = "all";
  state.selectionAnchorId = null;
  state.isContentFilterOpen = false;
  if (el.searchInput) el.searchInput.value = "";
  state.verifyStats = null;
  state.previewItem = null;
  state.ccLinks.rows = [];
  state.ccLinks.masterEntries = 0;
  state.ccLinks.isDirty = false;
  state.ccLinks.sourceSignature = "";
  closeMenus();
  renderPreservingAnalysisScroll(owner);

  try {
    const result = await invoke("verify_ccs", {
      payload: {
        inputFile,
        modsFolder: modsFolder || null,
        downloadsFolder: state.sims3Sources.downloadsFolder || null,
        dcbackupFolder: state.sims3Sources.dcbackupFolder || null,
        dccacheFolder: state.sims3Sources.dccacheFolder || null,
        downloadsEnabled,
        dcbackupEnabled,
        dccacheEnabled,
        organizeByUsage: options.organizeByUsage ?? /\.sims3(?:\.backup)?$/i.test(inputFile),
        language: state.lang,
      },
    });

    state.foundItems = result.items || [];
    if (typeof el !== "undefined" && el.packageList) el.packageList.scrollTop = 0;
    state.verifyStats = result.stats || null;
    state.selectedItems = initialSelectedItems();

    if (state.foundItems[0]) {
      await loadPreview(state.foundItems[0]);
    }
  } catch (error) {
    state.isVerifying = false;
    if (owner === "library") state.libraryResultsModalOpen = false;
    if (owner === "save") state.saveResultsModalOpen = false;
    renderPreservingAnalysisScroll(owner);
    if (!state.operationCancelRequested) {
      console.error(error);
      await showError(`${t("verify")}\n${String(error)}`);
    }
  } finally {
    state.isVerifying = false;
    state.verifyProgress = 100;
    state.verifyMessage = "";
    storeAnalysisSession(state.analysisOwner);
    renderPreservingAnalysisScroll(owner);
  }
}

async function loadPreview(item) {
  try {
    const preview = await invoke("get_package_preview", { payload: { item } });
    state.previewItem = preview;
    renderPreservingAnalysisScroll(state.analysisOwner);
  } catch (error) {
    console.error(error);
  }
}

async function revealPreviewItem() {
  if (!state.previewItem?.path) return;

  try {
    await revealItemInDir(state.previewItem.path);
  } catch (error) {
    console.error(error);
  }
}

function firstExportPath(value) {
  if (typeof value === "string" && value.trim()) return value;
  if (Array.isArray(value)) {
    for (const entry of value) {
      const path = firstExportPath(entry);
      if (path) return path;
    }
    return "";
  }
  if (!value || typeof value !== "object") return "";

  const directPathKeys = [
    "path",
    "outputPath",
    "folder",
    "folderPath",
    "directory",
    "destination",
    "destinationFolder",
    "root",
    "rootPath",
  ];
  for (const key of directPathKeys) {
    const path = firstExportPath(value[key]);
    if (path) return path;
  }

  const collectionKeys = ["paths", "outputPaths", "files", "folders", "items"];
  for (const key of collectionKeys) {
    const path = firstExportPath(value[key]);
    if (path) return path;
  }

  return "";
}

async function revealExportDestination(exportResult, fallbackFolder) {
  const targetPath = firstExportPath(exportResult) || fallbackFolder;
  if (!targetPath) return;

  try {
    await revealItemInDir(targetPath);
  } catch (error) {
    console.error("Export completed, but the exported item could not be revealed:", error);
    if (fallbackFolder) {
      try {
        await openPath(fallbackFolder);
      } catch (openError) {
        console.error("Export completed, but the destination folder could not be opened:", openError);
      }
    }
  }
}

async function exportSelected() {
  if (!state.selectedItems.length) return;

  closeMenus();
  const destinationFolder = await open({
    directory: true,
    multiple: false,
    defaultPath: rememberedFolder(STORAGE_KEYS.exportFolder, state.destinationFolder),
    title: state.analysisOwner === "save"
      ? t("exportSaveFolderDialog")
      : t("exportFolderDialog"),
  });
  if (typeof destinationFolder !== "string") return;

  render();

  let exportResult;
  try {
    exportResult = await invoke("export_ccs", {
      payload: {
        selectedItems: currentSelectedItems(),
        inputFile: state.selectedFile,
        destFolder: destinationFolder,
        includeInputFile: state.analysisOwner === "library",
      },
    });
  } catch (error) {
    console.error(error);
    await showError(`${t("export")}\n${String(error)}`);
    return;
  }

  rememberExportFolder(destinationFolder);
  renderPreservingAnalysisScroll(state.analysisOwner);
  await revealExportDestination(exportResult, destinationFolder);
}

async function zipSelected() {
  if (!state.selectedItems.length) return;

  closeMenus();
  const destinationFolder = await open({
    directory: true,
    multiple: false,
    defaultPath: rememberedFolder(STORAGE_KEYS.exportFolder, state.destinationFolder),
    title: state.analysisOwner === "save"
      ? t("exportSaveZipDialog")
      : t("exportZipDialog"),
  });
  if (typeof destinationFolder !== "string") return;

  state.isZipping = true;
  state.operationCancelRequested = false;
  state.zipProgress = 0;
  state.zipMessage = t("zipPreparing");
  renderPreservingAnalysisScroll(state.analysisOwner);

  let zipPath;
  try {
    zipPath = await invoke("zip_ccs", {
      payload: {
        selectedItems: currentSelectedItems(),
        inputFile: state.selectedFile,
        destFolder: destinationFolder,
        includeInputFile: state.analysisOwner === "library",
      },
    });
    rememberExportFolder(destinationFolder);
  } catch (error) {
    state.isZipping = false;
    renderPreservingAnalysisScroll(state.analysisOwner);
    if (!state.operationCancelRequested) {
      console.error(error);
      await showError(`${t("zip")}\n${String(error)}`);
    }
    return;
  } finally {
    state.isZipping = false;
    state.zipProgress = 100;
    state.zipMessage = "";
    renderPreservingAnalysisScroll(state.analysisOwner);
  }

  try {
    await revealItemInDir(zipPath);
  } catch (error) {
    console.error("ZIP created, but it could not be revealed in the destination folder:", error);
  }
}

function clearResults(resetPaths = true) {
  state.isVerifying = false;
  state.verifyProgress = 0;
  state.isZipping = false;
  state.zipProgress = 0;
  state.zipMessage = "";
  state.foundItems = [];
  state.selectedItems = initialSelectedItems();
  state.search = "";
  state.activeContentFilter = "all";
  state.selectionAnchorId = null;
  state.isContentFilterOpen = false;
  if (el.searchInput) el.searchInput.value = "";
  state.verifyStats = null;
  state.previewItem = null;
  state.ccLinks.rows = [];
  state.ccLinks.masterEntries = 0;
  state.ccLinks.isDirty = false;
  state.ccLinks.sourceSignature = "";
  state.currentPage = "packer";
  if (resetPaths) state.analysisOwner = "standard";

  if (resetPaths) {
    state.selectedFile = "";
    state.modsFolder = "";
    state.destinationFolder = "";
  }

  closeMenus();
  storeAnalysisSession(state.analysisOwner);
  render();
}

function bindDragAndDrop() {
  const zone = el.fileDropZone;
  const appWindow = getCurrentWindow();

  ["dragenter", "dragover"].forEach((eventName) => {
    zone.addEventListener(eventName, (event) => {
      event.preventDefault();
      zone.classList.add("drag-over");
    });
  });

  zone.addEventListener("dragleave", (event) => {
    event.preventDefault();
    zone.classList.remove("drag-over");
  });

  zone.addEventListener("drop", (event) => {
    event.preventDefault();
    zone.classList.remove("drag-over");
  });

  appWindow.onDragDropEvent((event) => {
    if (event.payload.type === "over") {
      zone.classList.add("drag-over");
      return;
    }

    if (event.payload.type === "drop") {
      zone.classList.remove("drag-over");

      const paths = event.payload.paths || [];
      if (!paths.length) return;
      if (paths.length > 1) {
        void showWarning(t("oneFileOnly"));
        return;
      }

      const filePath = paths[0];
      void validateAndSetInput(filePath);
      return;
    }

    if (event.payload.type === "leave") {
      zone.classList.remove("drag-over");
    }
  });
}


function storeAnalysisSession(owner = state.analysisOwner) {
  if (!owner || !state.analysisSessions) return;
  state.analysisSessions[owner] = {
    selectedFile: state.selectedFile,
    foundItems: [...state.foundItems],
    selectedItems: [...state.selectedItems],
    search: state.search,
    activeContentFilter: state.activeContentFilter,
    selectionAnchorId: state.selectionAnchorId,
    verifyStats: state.verifyStats,
    previewItem: state.previewItem,
    ccLinksRows: [...state.ccLinks.rows],
    ccLinksMasterEntries: state.ccLinks.masterEntries,
    ccLinksIsDirty: state.ccLinks.isDirty,
    ccLinksSourceSignature: state.ccLinks.sourceSignature,
  };
}

function restoreAnalysisSession(owner) {
  const session = state.analysisSessions?.[owner] || null;
  state.analysisOwner = owner;
  state.selectedFile = session?.selectedFile || "";
  state.foundItems = session?.foundItems ? [...session.foundItems] : [];
  state.selectedItems = session?.selectedItems ? [...session.selectedItems] : initialSelectedItems();
  state.search = session?.search || "";
  state.activeContentFilter = session?.activeContentFilter || "all";
  state.selectionAnchorId = session?.selectionAnchorId ?? null;
  state.verifyStats = session?.verifyStats || null;
  state.previewItem = session?.previewItem || null;
  state.ccLinks.rows = session?.ccLinksRows ? [...session.ccLinksRows] : [];
  state.ccLinks.masterEntries = session?.ccLinksMasterEntries || 0;
  state.ccLinks.isDirty = !!session?.ccLinksIsDirty;
  state.ccLinks.sourceSignature = session?.ccLinksSourceSignature || "";
  state.isContentFilterOpen = false;
  if (el.searchInput) el.searchInput.value = state.search;
}

function setMainTab(tab) {
  if (state.isVerifying || state.isZipping) return;
  if (tab !== state.mainTab) {
    storeAnalysisSession(state.analysisOwner);
    state.mainTab = tab;
    restoreAnalysisSession(tab);
  }
  state.currentPage = "packer";
  closeMenus();
  if (tab === "library" && !state.library.loaded && !state.library.loading) void scanLibrary();
  if (tab === "save" && !state.saves.loaded && !state.saves.loading) void scanSaveGames();
  render();
}

function preferredSims3RootHint() {
  // An explicitly selected root always wins. The Mods folder can also serve
  // as a hint to locate its enclosing Electronic Arts/The Sims 3 directory.
  return localStorage.getItem(STORAGE_KEYS.gameRoot)
    || state.modsFolder
    || state.sims3Sources.rootFolder
    || state.selectedFile
    || null;
}

async function selectMissingSims3Root(error) {
  if (!String(error).includes("SIMS3_ROOT_NOT_FOUND")) return null;
  const chosen = await showConfirm(t("chooseGameFolderPrompt"), {
    okText: t("chooseGameFolder"),
    dismissValue: false,
    escapeValue: false,
  });
  if (!chosen) return null;
  let selected;
  try {
    selected = await open({ directory: true, multiple: false });
    if (typeof selected !== "string") return null;
    const sources = await invoke("detect_sims3_sources", { rootHint: selected });
    if (!sources.rootFolder) {
      await showWarning(sources.message || t("chooseGameFolderPrompt"));
      return null;
    }
    localStorage.setItem(STORAGE_KEYS.gameRoot, sources.rootFolder);
    await initializeSims3Sources();
    return sources.rootFolder;
  } catch (failure) {
    console.error("The Sims 3 folder selection failed:", failure);
    await showError(String(failure));
    return null;
  }
}

async function scanLibrary({ preserveScroll = false } = {}) {
  if (state.library.loading) return;
  state.library.loading = true;
  render();
  try {
    const requestedLang = state.lang;
    let result;
    try {
      result = await invoke("scan_library", {
        lang: requestedLang, rootHint: preferredSims3RootHint(),
      });
    } catch (error) {
      const selectedRoot = await selectMissingSims3Root(error);
      if (!selectedRoot) {
        if (!String(error).includes("SIMS3_ROOT_NOT_FOUND")) throw error;
        return;
      }
      result = await invoke("scan_library", { lang: requestedLang, rootHint: selectedRoot });
    }
    if (state.lang !== requestedLang) return;
    state.library.items = Array.isArray(result.items) ? result.items : [];
    if (!preserveScroll && typeof el !== "undefined" && el.libraryGrid) el.libraryGrid.scrollTop = 0;
    const visible = state.library.items.filter(item => item.kind === state.library.kind);
    if (!visible.some(item => item.id === state.library.selectedId)) {
      state.library.selectedId = visible[0]?.id || "";
    }
  } catch (error) {
    console.error("Library scan failed:", error);
    await showError(String(error));
  } finally {
    state.library.loaded = true;
    state.library.loading = false;
    render();
  }
}

async function scanSaveGames() {
  if (state.saves.loading) return;
  state.saves.loading = true;
  render();
  try {
    let result;
    try {
      result = await invoke("scan_save_games", { rootHint: preferredSims3RootHint() });
    } catch (error) {
      const selectedRoot = await selectMissingSims3Root(error);
      if (!selectedRoot) {
        if (!String(error).includes("SIMS3_ROOT_NOT_FOUND")) throw error;
        return;
      }
      result = await invoke("scan_save_games", { rootHint: selectedRoot });
    }
    state.saves.items = Array.isArray(result.items) ? result.items : [];
    if (typeof el !== "undefined" && el.saveList) el.saveList.scrollTop = 0;
    if (!state.saves.items.some(item => item.id === state.saves.selectedId)) {
      state.saves.selectedId = state.saves.items[0]?.id || "";
    }
  } catch (error) {
    console.error("Save Game scan failed:", error);
    await showError(String(error));
  } finally {
    state.saves.loaded = true;
    state.saves.loading = false;
    render();
  }
}

function localizedValue(value) {
  return value ? (I18N[state.lang]?.[value] || value) : "—";
}

function formatTimestamp(seconds) {
  if (!seconds) return "—";
  try { return new Date(Number(seconds) * 1000).toLocaleString(); }
  catch { return "—"; }
}

function currentLibraryItems() {
  const q = state.library.search.trim().toLowerCase();
  return state.library.items
    .filter((item) => item.kind === state.library.kind)
    .filter((item) => !q || `${item.name} ${item.fileName}`.toLowerCase().includes(q));
}

function renderLibrary() {
  if (!el.libraryGrid) return;
  el.libraryTabs.forEach((button) => {
    const kind = button.dataset.libraryKind;
    const key = kind === "sim" ? "librarySim"
      : kind === "household" ? "libraryHousehold"
      : kind === "householdLot" ? "libraryHouseholdLot"
      : "libraryLot";
    button.textContent = t(key);
    button.classList.toggle("active", kind === state.library.kind);
  });
  el.librarySearch.placeholder = t("librarySearch");
  if (document.activeElement !== el.librarySearch) el.librarySearch.value = state.library.search;
  el.libraryGrid.setAttribute("aria-busy", String(state.library.loading));
  el.libraryGrid.innerHTML = "";
  const items = currentLibraryItems();
  if (!items.length) {
    const empty = document.createElement("div");
    empty.className = "library-empty";
    empty.textContent = state.library.loading ? t("scanning") : t("noLibraryItems");
    el.libraryGrid.appendChild(empty);
  }
  for (const item of items) {
    const button = document.createElement("button");
    button.className = "library-thumb-card" + (item.id === state.library.selectedId ? " active" : "");
    button.type = "button";
    button.title = item.path;
    const image = item.thumbnailBase64
      ? `<img src="data:image/png;base64,${item.thumbnailBase64}" alt="" />`
      : `<img src="${noPreviewImage}" alt="" />`;
    button.innerHTML = `${image}<b></b><small></small>`;
    button.querySelector("b").textContent = item.name;
    button.querySelector("small").textContent = item.fileName;
    button.addEventListener("click", () => {
      const scrollTop = el.libraryGrid.scrollTop;
      state.library.selectedId = item.id;
      render();
      el.libraryGrid.scrollTop = scrollTop;
    });
    el.libraryGrid.appendChild(button);
  }

  const item = state.library.items.find((candidate) => candidate.id === state.library.selectedId);
  el.libraryPreview.classList.toggle("hidden", !item);
  el.libraryPreview.classList.toggle("clickable", !!item?.path);
  el.libraryPreview.tabIndex = item?.path ? 0 : -1;
  el.libraryPreview.setAttribute("role", item?.path ? "button" : "presentation");
  el.libraryPreview.setAttribute("aria-disabled", String(!item?.path));
  el.libraryPreview.title = item?.path || "";
  if (!item) return;
  el.libraryPreviewThumb.src = item.thumbnailBase64 ? `data:image/png;base64,${item.thumbnailBase64}` : noPreviewImage;
  el.libraryPreviewKind.textContent = item.kind === "householdLot" ? t("libraryHouseholdLot")
    : item.kind === "household" ? t("libraryHousehold")
    : item.kind === "lot" ? t("libraryLot") : t("librarySim");
  el.libraryPreviewName.textContent = item.name;
  el.libraryPreviewFile.textContent = item.fileName;
  const meta = [];
  if (item.kind === "sim") {
    if (item.gender) meta.push([t("gender"), localizedValue(item.gender)]);
    if (item.age) meta.push([t("age"), localizedValue(item.age)]);
    if (item.species) meta.push([t("species"), localizedValue(item.species)]);
  }
  if (item.householdName) meta.push([t("householdName"), item.householdName]);
  if (item.simCount) meta.push([t("simCount"), String(item.simCount)]);
  if (item.lotWidth && item.lotHeight) meta.push([t("lotSize"), `${item.lotWidth} × ${item.lotHeight}`]);
  if (item.lotType) {
    const type = [localizedValue(item.lotType), item.lotSubtype ? localizedValue(item.lotSubtype) : ""].filter(Boolean).join(" — ");
    meta.push([t("lotType"), type]);
  }
  if (item.createdAt) meta.push([t("created"), formatTimestamp(item.createdAt)]);
  el.libraryPreviewMeta.innerHTML = "";
  for (const [label, value] of meta) {
    const dt = document.createElement("dt"); dt.textContent = label;
    const dd = document.createElement("dd"); dd.textContent = value;
    el.libraryPreviewMeta.append(dt, dd);
  }
  el.libraryAnalyzeBtn.textContent = t("analyzeCcs");
  el.libraryAnalyzeBtn.classList.remove("hidden");
}

function currentSaveItems() {
  const q = state.saves.search.trim().toLowerCase();
  return state.saves.items.filter((item) => {
    if (!q) return true;
    const fileName = item.path.split(/[\\/]/).pop() || item.path;
    return `${item.name} ${fileName} ${item.worldName || ""} ${item.householdName || ""}`
      .toLowerCase()
      .includes(q);
  });
}

function renderSaves() {
  if (!el.saveList) return;
  if (el.saveListTitle) el.saveListTitle.textContent = t("saveGames");
  if (el.saveSearch) {
    el.saveSearch.placeholder = t("saveSearch");
    if (document.activeElement !== el.saveSearch) el.saveSearch.value = state.saves.search;
  }

  el.saveList.setAttribute("aria-busy", String(state.saves.loading));
  el.saveList.innerHTML = "";
  const items = currentSaveItems();
  if (!items.length) {
    const empty = document.createElement("div");
    empty.className = "library-empty";
    empty.textContent = state.saves.loading ? t("scanning") : t("noSaves");
    el.saveList.appendChild(empty);
  }

  for (const item of items) {
    const button = document.createElement("button");
    button.type = "button";
    button.className = "library-thumb-card" + (item.id === state.saves.selectedId ? " active" : "");
    button.title = item.path;
    const image = item.thumbnailBase64
      ? `<img src="data:image/png;base64,${item.thumbnailBase64}" alt="" />`
      : `<img src="${noPreviewImage}" alt="" />`;
    button.innerHTML = `${image}<b></b><small></small>`;
    button.querySelector("b").textContent = item.name;
    button.querySelector("small").textContent = item.path.split(/[\\/]/).pop() || item.path;
    button.addEventListener("click", () => {
      state.saves.selectedId = item.id;
      render();
    });
    el.saveList.appendChild(button);
  }

  const item = state.saves.items.find((candidate) => candidate.id === state.saves.selectedId);
  el.saveDetail.classList.toggle("hidden", !item);
  if (!item) return;

  if (el.savePreviewThumb) {
    el.savePreviewThumb.src = item.thumbnailBase64
      ? `data:image/png;base64,${item.thumbnailBase64}`
      : noPreviewImage;
  }
  if (el.savePreviewKind) el.savePreviewKind.textContent = t("modeSave");
  el.saveDetailName.textContent = item.name;
  el.saveDetailFile.textContent = item.path.split(/[\\/]/).pop() || item.path;
  el.saveDetailMeta.innerHTML = "";

  const meta = [];
  if (item.worldName) meta.push([t("world"), item.worldName]);
  if (item.householdName) meta.push([t("householdName"), item.householdName]);
  if (item.modifiedAt) meta.push([t("modified"), formatTimestamp(item.modifiedAt)]);
  for (const [label, value] of meta) {
    const dt = document.createElement("dt"); dt.textContent = label;
    const dd = document.createElement("dd"); dd.textContent = value;
    el.saveDetailMeta.append(dt, dd);
  }

  el.saveAnalyzeBtn.textContent = t("analyzeCcs");
}

function renderAuxResults() {
  el.auxResults?.classList.add("hidden");
}

async function analyzeLibrarySelection() {
  const item = state.library.items.find((candidate) => candidate.id === state.library.selectedId);
  if (!item) return;
  state.libraryResultsModalOpen = true;
  await verify({ inputFile: item.path, autoSources: true, organizeByUsage: false, owner: "library" });
}

async function analyzeSaveSelection() {
  const item = state.saves.items.find((candidate) => candidate.id === state.saves.selectedId);
  if (!item) return;
  state.saveResultsModalOpen = true;
  await verify({ inputFile: item.path, autoSources: true, organizeByUsage: true, owner: "save" });
}

async function setupProgressListener() {
  await listen("verify-progress", (event) => {
    state.verifyProgress = Number(event.payload.progress || 0);
    if (event.payload.message) state.verifyMessage = event.payload.message;
    state.verifyProcessed = Number(event.payload.processed || 0);
    state.verifyTotal = Number(event.payload.total || 0);
    updateProgressUi(state.verifyProgress, state.verifyMessage || t("scanning"));
  });
}

async function setupZipProgressListener() {
  await listen("zip-progress", (event) => {
    state.zipProgress = Number(event.payload.progress || 0);
    state.zipMessage = event.payload.message || "";
    updateProgressUi(state.zipProgress, state.zipMessage || t("zipPreparing"));
  });
}

function setupEvents() {
  el.langToggleBtn.addEventListener("click", (event) => {
    event.stopPropagation();
    state.isLangMenuOpen = !state.isLangMenuOpen;
    state.isSims3PackOpen = false;
    state.isContentFilterOpen = false;
    render();
  });

  el.langMenuItems.forEach((button) => {
    button.addEventListener("click", (event) => {
      event.stopPropagation();
      setLang(button.dataset.lang);
    });
  });

  el.pickSims3PackBtn.addEventListener("click", (event) => {
    event.stopPropagation();
    if (el.pickSims3PackBtn.disabled) return;
    state.isSims3PackOpen = !state.isSims3PackOpen;
    state.isLangMenuOpen = false;
    state.isContentFilterOpen = false;
    render();
  });

  for (const [checkbox, key] of [
    [el.sourceDownloads, "downloads"],
    [el.sourceDCBackup, "dcbackup"],
    [el.sourceDCCache, "dccache"],
  ]) {
    checkbox.addEventListener("click", (event) => event.stopPropagation());
    checkbox.addEventListener("change", (event) => {
      event.stopPropagation();
      setSims3SourceEnabled(key, event.currentTarget.checked);
    });
  }

  document.addEventListener("click", (event) => {
    let changed = false;
    if (state.isLangMenuOpen && !el.langDropdown?.contains(event.target)) {
      state.isLangMenuOpen = false;
      changed = true;
    }
    if (state.isSims3PackOpen && !el.sims3PackBlock?.contains(event.target)) {
      state.isSims3PackOpen = false;
      changed = true;
    }
    if (state.isContentFilterOpen && !el.contentFilterDropdown?.contains(event.target)) {
      state.isContentFilterOpen = false;
      changed = true;
    }
    if (changed) render();
  });

  if (el.contentFilterToggleBtn) {
    el.contentFilterToggleBtn.addEventListener("click", (event) => {
      event.stopPropagation();
      state.isContentFilterOpen = !state.isContentFilterOpen;
      state.isLangMenuOpen = false;
      state.isSims3PackOpen = false;
      render();
    });
  }

  if (el.searchInput) {
    el.searchInput.addEventListener("input", (event) => {
      state.search = event.currentTarget.value;
      state.selectionAnchorId = null;
      if (state.previewItem && !getVisibleFoundItems().some((item) => item.id === state.previewItem.id)) {
        state.previewItem = null;
      }
      render();
    });
  }

  el.modeStandardBtn.addEventListener("click", () => setMainTab("standard"));
  el.modeLibraryBtn.addEventListener("click", () => setMainTab("library"));
  el.modeSaveBtn.addEventListener("click", () => setMainTab("save"));
  el.pickFileBtn.addEventListener("click", pickInputFile);
  el.pickModsBtn.addEventListener("click", pickModsFolder);
  el.verifyBtn.addEventListener("click", verify);
  el.cancelOperationBtn?.addEventListener("click", cancelCurrentOperation);
  el.exportBtn.addEventListener("click", exportSelected);
  el.zipBtn.addEventListener("click", zipSelected);
  el.ccLinksBtn.addEventListener("click", openCcLinksPage);
  el.clearBtn.addEventListener("click", () => clearResults(true));
  el.ccLinksBackBtn.addEventListener("click", closeCcLinksPage);
  el.ccLinksPickMasterBtn.addEventListener("click", pickCcLinksMaster);
  el.ccLinksSaveMasterBtn?.addEventListener("click", () => saveCcCatalog(false));
  el.ccLinksAutosave?.addEventListener("change", (event) => {
    state.ccLinks.autoSave = !!event.currentTarget.checked;
    localStorage.setItem("veigaS3ccPacker.ccLinksAutoSave", String(state.ccLinks.autoSave));
    if (state.ccLinks.autoSave && state.ccLinks.isDirty && ccLinksMasterWritable()) {
      clearTimeout(ccLinksAutosaveTimer);
      ccLinksAutosaveTimer = setTimeout(() => saveCcCatalog(true), 150);
    }
    render();
  });

  el.ccLinksFilterButtons.forEach((button) => {
    button.addEventListener("click", () => {
      state.ccLinks.filter = button.dataset.ccFilter || "matched";
      render();
    });
  });
  el.ccLinksExportButtons.forEach((button) => {
    button.addEventListener("click", () => exportCcLinks(button.dataset.format));
  });

  if (el.previewCard) {
    el.previewCard.addEventListener("click", revealPreviewItem);
    el.previewCard.addEventListener("keydown", (event) => {
      if (event.key !== "Enter" && event.key !== " ") return;
      event.preventDefault();
      revealPreviewItem();
    });
  }

  if (el.selectAllBtn) {
    el.selectAllBtn.addEventListener("click", () => {
      closeMenus();
      state.selectedItems = selectAllVisible(state.selectedItems, getVisibleFoundItems());
      state.selectionAnchorId = null;
      render();
    });
  }

  if (el.selectVisible) {
    el.selectVisible.addEventListener("change", () => {
      state.selectedItems = el.selectVisible.checked
        ? selectAllVisible(state.selectedItems, getVisibleFoundItems())
        : selectNoneVisible(state.selectedItems, getVisibleFoundItems());
      state.selectionAnchorId = null;
      render();
    });
  }

  if (el.selectNoneBtn) {
    el.selectNoneBtn.addEventListener("click", () => {
      closeMenus();
      state.selectedItems = selectNoneVisible(state.selectedItems, getVisibleFoundItems());
      state.selectionAnchorId = null;
      render();
    });
  }


  el.libraryTabs.forEach((button) => button.addEventListener("click", () => {
    state.library.kind = button.dataset.libraryKind || "sim";
    state.library.selectedId = currentLibraryItems()[0]?.id || "";
    render();
  }));
  el.librarySearch?.addEventListener("input", (event) => {
    state.library.search = event.currentTarget.value;
    const visible = currentLibraryItems();
    if (!visible.some((item) => item.id === state.library.selectedId)) state.library.selectedId = visible[0]?.id || "";
    renderLibrary();
  });
  el.libraryAnalyzeBtn?.addEventListener("click", analyzeLibrarySelection);
  el.analysisResultsClose?.addEventListener("click", closeAnalysisResultsModal);
  document.addEventListener("keydown", (event) => {
    if (event.key !== "Tab" || !el.analysisResultsOverlay || el.analysisResultsOverlay.classList.contains("hidden")) return;
    const focusable = [...el.analysisResultsModal.querySelectorAll("button, input, select, textarea, a[href], [tabindex]:not([tabindex='-1'])")]
      .filter((node) => !node.disabled && node.offsetParent !== null);
    if (!focusable.length) return;
    const first = focusable[0];
    const last = focusable[focusable.length - 1];
    if (event.shiftKey && (document.activeElement === first || !el.analysisResultsModal.contains(document.activeElement))) {
      event.preventDefault(); last.focus();
    } else if (!event.shiftKey && (document.activeElement === last || !el.analysisResultsModal.contains(document.activeElement))) {
      event.preventDefault(); first.focus();
    }
  });
  el.analysisResultsOverlay?.addEventListener("click", (event) => {
    if (event.target === el.analysisResultsOverlay) closeAnalysisResultsModal();
  });
  el.saveSearch?.addEventListener("input", (event) => {
    state.saves.search = event.currentTarget.value;
    const visible = currentSaveItems();
    if (!visible.some((item) => item.id === state.saves.selectedId)) {
      state.saves.selectedId = visible[0]?.id || "";
    }
    renderSaves();
  });
  el.saveAnalyzeBtn?.addEventListener("click", analyzeSaveSelection);
  el.auxSearch?.addEventListener("input", (event) => { state.search = event.currentTarget.value; render(); });
  el.auxFilter?.addEventListener("change", (event) => { state.activeContentFilter = event.currentTarget.value; render(); });
  el.auxExportBtn?.addEventListener("click", exportSelected);
  el.auxZipBtn?.addEventListener("click", zipSelected);
  el.auxCcLinksBtn?.addEventListener("click", openCcLinksPage);

  document.addEventListener("keydown", (event) => {
    const analysisModalOpen =
      (state.analysisOwner === "library" && state.libraryResultsModalOpen) ||
      (state.analysisOwner === "save" && state.saveResultsModalOpen);
    if (event.key === "Escape" && analysisModalOpen) closeAnalysisResultsModal();
  });

  bindDragAndDrop();
}

initModal({ getLanguage: () => state.lang });
setupEvents();
setupProgressListener();
setupZipProgressListener();
initializeSims3Sources();
render();