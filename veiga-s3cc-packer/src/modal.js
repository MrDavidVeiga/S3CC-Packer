export const MODAL_TEXT = Object.freeze({
  en: Object.freeze({
    ok: "OK",
    cancel: "Cancel",
    close: "Close",
    information: "Information",
    success: "Success",
    warning: "Warning",
    error: "Error",
    confirmation: "Confirmation",
  }),
  pt: Object.freeze({
    ok: "OK",
    cancel: "Cancelar",
    close: "Fechar",
    information: "Informação",
    success: "Sucesso",
    warning: "Aviso",
    error: "Erro",
    confirmation: "Confirmação",
  }),
  es: Object.freeze({
    ok: "OK",
    cancel: "Cancelar",
    close: "Cerrar",
    information: "Información",
    success: "Éxito",
    warning: "Aviso",
    error: "Error",
    confirmation: "Confirmación",
  }),
});

const TYPE_TITLE_KEY = Object.freeze({
  info: "information",
  success: "success",
  warning: "warning",
  error: "error",
  confirm: "confirmation",
});

export function normalizeModalLanguage(language) {
  const value = String(language || "").trim().toLowerCase();
  return value === "pt" || value === "es" ? value : "en";
}

function normalizeType(type) {
  const value = String(type || "info").toLowerCase();
  return Object.hasOwn(TYPE_TITLE_KEY, value) ? value : "info";
}

export function modalLabels(type, language) {
  const normalizedType = normalizeType(type);
  const text = MODAL_TEXT[normalizeModalLanguage(language)];
  return {
    title: text[TYPE_TITLE_KEY[normalizedType]],
    ok: text.ok,
    cancel: text.cancel,
    close: text.close,
  };
}

export function createModalManager({ adapter, getLanguage = () => "en" }) {
  if (!adapter || typeof adapter.open !== "function" || typeof adapter.close !== "function") {
    throw new TypeError("A modal adapter with open() and close() is required.");
  }

  let active = null;

  const settle = (value) => {
    if (!active) return;
    const current = active;
    active = null;
    adapter.close();
    current.resolve(value);
  };

  const showModal = (options = {}) => {
    if (active) settle(active.isConfirm ? false : true);

    const type = normalizeType(options.type);
    const isConfirm = type === "confirm";
    const labels = modalLabels(type, options.language || getLanguage());
    const dismissValue = Object.prototype.hasOwnProperty.call(options, "dismissValue")
      ? options.dismissValue
      : (isConfirm ? false : true);
    const escapeValue = Object.prototype.hasOwnProperty.call(options, "escapeValue")
      ? options.escapeValue
      : dismissValue;
    const config = {
      type,
      title: options.title || labels.title,
      message: String(options.message ?? ""),
      okText: options.okText || labels.ok,
      cancelText: options.cancelText || labels.cancel,
      closeText: options.closeText || labels.close,
      dangerous: Boolean(options.dangerous),
      isConfirm,
      // David: a dialog whose only action is Okay/OK or Close/Fechar gets no X close
      // button; confirmations (Cancel + OK) keep it.
      showClose: isConfirm,
      variant: options.variant === "file-folder-choice" ? "file-folder-choice" : "",
      initialFocus: isConfirm ? "cancel" : "confirm",
    };

    return new Promise((resolve) => {
      active = { resolve, isConfirm };
      adapter.open(config, {
        confirm: () => settle(true),
        cancel: () => settle(false),
        dismiss: () => settle(dismissValue),
        escape: () => {
          if (options.escapeCloses === false) return;
          settle(escapeValue);
        },
      });
    });
  };

  return {
    showModal,
    showInfo: (message, options = {}) => showModal({ ...options, type: "info", message }),
    showSuccess: (message, options = {}) => showModal({ ...options, type: "success", message }),
    showWarning: (message, options = {}) => showModal({ ...options, type: "warning", message }),
    showError: (message, options = {}) => showModal({ ...options, type: "error", message }),
    showConfirm: (message, options = {}) => showModal({ ...options, type: "confirm", message }),
    isOpen: () => active !== null,
  };
}

export function createDomModalAdapter(rootDocument = document) {
  const overlay = rootDocument.querySelector("#app-modal-overlay");
  const dialog = rootDocument.querySelector("#app-modal");
  const title = rootDocument.querySelector("#app-modal-title");
  const message = rootDocument.querySelector("#app-modal-message");
  const actions = rootDocument.querySelector("#app-modal-actions");
  const closeButton = rootDocument.querySelector("#app-modal-close");

  if (!overlay || !dialog || !title || !message || !actions || !closeButton) {
    throw new Error("Modal markup is incomplete.");
  }

  let previousFocus = null;
  let keydownHandler = null;
  let closeHandler = null;

  const focusableButtons = () => [
    ...(closeButton.classList.contains("hidden") ? [] : [closeButton]),
    ...actions.querySelectorAll("button:not([disabled])"),
  ];

  return {
    open(config, handlers) {
      previousFocus = rootDocument.activeElement;
      dialog.dataset.modalType = config.type;
      dialog.dataset.modalVariant = config.variant;
      title.textContent = config.title;
      message.textContent = config.message;
      closeButton.classList.toggle("hidden", !config.showClose);
      closeButton.setAttribute("aria-label", config.closeText);
      closeButton.title = config.closeText;
      actions.innerHTML = "";

      const cancelButton = config.isConfirm ? rootDocument.createElement("button") : null;
      if (cancelButton) {
        cancelButton.type = "button";
        cancelButton.className = "secondary-btn";
        cancelButton.textContent = config.cancelText;
        cancelButton.addEventListener("click", handlers.cancel);
        actions.appendChild(cancelButton);
      }

      const confirmButton = rootDocument.createElement("button");
      confirmButton.type = "button";
      confirmButton.className = config.isConfirm && config.dangerous ? "danger-btn" : "primary-btn";
      confirmButton.textContent = config.okText;
      confirmButton.addEventListener("click", handlers.confirm);
      actions.appendChild(confirmButton);

      closeHandler = handlers.dismiss;
      closeButton.addEventListener("click", closeHandler);

      keydownHandler = (event) => {
        if (event.key === "Escape") {
          event.preventDefault();
          handlers.escape();
          return;
        }
        if (event.key !== "Tab") return;

        const focusable = focusableButtons();
        if (!focusable.length) {
          event.preventDefault();
          dialog.focus();
          return;
        }
        const first = focusable[0];
        const last = focusable[focusable.length - 1];
        if (event.shiftKey && rootDocument.activeElement === first) {
          event.preventDefault();
          last.focus();
        } else if (!event.shiftKey && rootDocument.activeElement === last) {
          event.preventDefault();
          first.focus();
        }
      };
      rootDocument.addEventListener("keydown", keydownHandler, true);

      overlay.classList.remove("hidden");
      overlay.setAttribute("aria-hidden", "false");
      const target = config.initialFocus === "cancel" && cancelButton ? cancelButton : confirmButton;
      target?.focus();
    },

    close() {
      if (keydownHandler) rootDocument.removeEventListener("keydown", keydownHandler, true);
      if (closeHandler) closeButton.removeEventListener("click", closeHandler);
      keydownHandler = null;
      closeHandler = null;
      overlay.classList.add("hidden");
      overlay.setAttribute("aria-hidden", "true");
      delete dialog.dataset.modalVariant;
      actions.innerHTML = "";
      const focusTarget = previousFocus;
      previousFocus = null;
      if (focusTarget && typeof focusTarget.focus === "function") focusTarget.focus();
    },
  };
}

let defaultManager = null;

export function initModal({ getLanguage = () => "en", rootDocument = document } = {}) {
  defaultManager = createModalManager({
    adapter: createDomModalAdapter(rootDocument),
    getLanguage,
  });
  return defaultManager;
}

function manager() {
  if (!defaultManager) throw new Error("initModal() must be called before showing a modal.");
  return defaultManager;
}

export function showModal(options) {
  return manager().showModal(options);
}

export function showInfo(message, options) {
  return manager().showInfo(message, options);
}

export function showSuccess(message, options) {
  return manager().showSuccess(message, options);
}

export function showWarning(message, options) {
  return manager().showWarning(message, options);
}

export function showError(message, options) {
  return manager().showError(message, options);
}

export function showConfirm(message, options) {
  return manager().showConfirm(message, options);
}
