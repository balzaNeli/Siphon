import { fireEvent, render, screen } from "@testing-library/react";
import { vi } from "vitest";
import { Modal } from "./Modal";

it("isolates the dialog, traps escaped focus and restores it after closing", () => {
  const { rerender } = render(<div className="app-shell"><button>Abrir</button></div>);
  const trigger = screen.getByText("Abrir");
  trigger.focus();
  const show = (close: () => void) => (
    <>
      <div className="app-shell"><button>Abrir</button></div>
      <Modal title="Janela" onClose={close}>
        <input data-initial-focus />
        <button>Salvar</button>
      </Modal>
    </>
  );
  rerender(show(vi.fn()));
  expect(screen.getByRole("dialog")).toHaveClass("modal-card");
  expect(trigger.parentElement).toHaveAttribute("inert");
  expect(screen.getByRole("textbox")).toHaveFocus();
  const last = screen.getByText("Salvar");
  last.focus();
  const close = vi.fn();
  rerender(show(close));
  expect(last).toHaveFocus();
  last.blur();
  fireEvent.keyDown(window, { key: "Tab" });
  expect(screen.getByLabelText("Fechar diálogo")).toHaveFocus();
  fireEvent.keyDown(window, { key: "Tab", shiftKey: true });
  expect(last).toHaveFocus();
  fireEvent.keyDown(window, { key: "Escape" });
  expect(close).toHaveBeenCalledOnce();
  rerender(<div className="app-shell"><button>Abrir</button></div>);
  expect(trigger.parentElement).not.toHaveAttribute("inert");
  expect(trigger).toHaveFocus();
});
