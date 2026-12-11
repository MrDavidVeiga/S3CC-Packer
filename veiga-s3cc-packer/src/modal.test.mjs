import test from "node:test";
import assert from "node:assert/strict";
import { createModalManager } from "./modal.js";

function harness(language = "en") {
  const state = { config: null, handlers: null, closes: 0 };
  const adapter = {
    open(config, handlers) {
      state.config = config;
      state.handlers = handlers;
    },
    close() {
      state.closes += 1;
    },
  };
  return {
    state,
    manager: createModalManager({ adapter, getLanguage: () => language }),
  };
}

test("modal info opens and closes", async () => {
  const { manager, state } = harness("pt");
  const result = manager.showInfo("Mensagem");
  assert.equal(manager.isOpen(), true);
  assert.equal(state.config.title, "Informação");
  state.handlers.confirm();
  assert.equal(await result, true);
  assert.equal(manager.isOpen(), false);
  assert.equal(state.closes, 1);
});

test("modal error opens and closes", async () => {
  const { manager, state } = harness("es");
  const result = manager.showError("Fallo");
  assert.equal(state.config.title, "Error");
  state.handlers.confirm();
  assert.equal(await result, true);
});

test("modal warning opens and closes", async () => {
  const { manager, state } = harness("en");
  const result = manager.showWarning("Warning body");
  assert.equal(state.config.title, "Warning");
  state.handlers.confirm();
  assert.equal(await result, true);
});

test("modal confirm resolves true from the confirm action", async () => {
  const { manager, state } = harness();
  const result = manager.showConfirm("Continue?");
  assert.equal(state.config.initialFocus, "cancel");
  state.handlers.confirm();
  assert.equal(await result, true);
});

test("modal confirm resolves false from Cancel", async () => {
  const { manager, state } = harness();
  const result = manager.showConfirm("Continue?", { dangerous: true });
  assert.equal(state.config.initialFocus, "cancel");
  state.handlers.cancel();
  assert.equal(await result, false);
});

test("Escape cancels confirmation", async () => {
  const { manager, state } = harness();
  const result = manager.showConfirm("Continue?");
  state.handlers.escape();
  assert.equal(await result, false);
});


test("modal confirmation can distinguish dismiss from the Cancel action", async () => {
  const { manager, state } = harness();
  const dismissed = manager.showConfirm("Choose input", {
    cancelText: "File",
    dismissValue: null,
    escapeValue: null,
  });
  state.handlers.dismiss();
  assert.equal(await dismissed, null);

  const cancelled = manager.showConfirm("Choose input", {
    cancelText: "File",
    dismissValue: null,
  });
  state.handlers.cancel();
  assert.equal(await cancelled, false);
});

test("modal confirmation can return a dedicated Escape value", async () => {
  const { manager, state } = harness();
  const result = manager.showConfirm("Choose input", { escapeValue: null });
  state.handlers.escape();
  assert.equal(await result, null);
});

test("File/Folder chooser has an isolated popup variant and preserves File/Folder/Escape semantics", async () => {
  const { manager, state } = harness("pt");
  const fileChoice = manager.showConfirm("O que você deseja selecionar?", {
    variant: "file-folder-choice",
    okText: "Pasta",
    cancelText: "Arquivo",
    dismissValue: null,
    escapeValue: null,
  });
  assert.equal(state.config.variant, "file-folder-choice");
  assert.equal(state.config.okText, "Pasta");
  assert.equal(state.config.cancelText, "Arquivo");
  state.handlers.cancel();
  assert.equal(await fileChoice, false);

  const folderChoice = manager.showConfirm("O que você deseja selecionar?", {
    variant: "file-folder-choice", okText: "Pasta", cancelText: "Arquivo",
    dismissValue: null, escapeValue: null,
  });
  state.handlers.confirm();
  assert.equal(await folderChoice, true);

  const otherConfirmation = manager.showConfirm("Excluir?");
  assert.equal(state.config.variant, "");
  state.handlers.escape();
  assert.equal(await otherConfirmation, false);
});

test("single-action (OK/Close) dialogs have no X; confirmations keep it", async () => {
  for (const show of ["showInfo", "showSuccess", "showWarning", "showError"]) {
    const { manager, state } = harness();
    const result = manager[show]("Body");
    assert.equal(state.config.showClose, false, show);
    state.handlers.confirm();
    assert.equal(await result, true);
  }
  const { manager, state } = harness();
  const result = manager.showConfirm("Continue?");
  assert.equal(state.config.showClose, true);
  state.handlers.cancel();
  assert.equal(await result, false);
});
