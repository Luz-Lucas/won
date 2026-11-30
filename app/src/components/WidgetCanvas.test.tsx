import { fireEvent, render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";
import WidgetCanvas, { SIZES, snap } from "./WidgetCanvas";
import { newWidget } from "../desktopToml";
import * as api from "../api";

describe("WidgetCanvas", () => {
  it("encaixa na grade", () => {
    expect(snap(33, 20)).toBe(40);
    expect(snap(29, 20)).toBe(20);
    expect(snap(-4, 10)).toBe(0);
  });

  it("adiciona um widget pelo botão", async () => {
    const onChange = vi.fn();
    render(<WidgetCanvas widgets={[]} onChange={onChange} />);
    await userEvent.click(screen.getByRole("button", { name: "+ Relógio" }));
    const list = onChange.mock.calls[0][0];
    expect(list).toHaveLength(1);
    expect(list[0].kind).toBe("clock");
    expect([list[0].width, list[0].height]).toEqual(SIZES.other.M);
  });

  it("troca o tamanho pelas predefinições e a cor pelas amostras", async () => {
    const w = newWidget("cpu", []);
    const onChange = vi.fn();
    render(<WidgetCanvas widgets={[w]} onChange={onChange} />);
    await userEvent.click(screen.getByRole("button", { name: "Tamanho G" }));
    expect([onChange.mock.calls[0][0][0].width, onChange.mock.calls[0][0][0].height]).toEqual(SIZES.other.G);
    await userEvent.click(screen.getByRole("button", { name: "Cor Claro" }));
    expect(onChange.mock.calls[1][0][0].background).toBe("#F2F4F7");
  });

  it("remove o widget selecionado", async () => {
    const onChange = vi.fn();
    render(<WidgetCanvas widgets={[newWidget("ram", [])]} onChange={onChange} />);
    await userEvent.click(screen.getByRole("button", { name: "Remover" }));
    expect(onChange).toHaveBeenCalledWith([]);
  });

  it("nota: carrega o texto do arquivo e grava ao digitar", async () => {
    vi.useFakeTimers({ shouldAdvanceTime: true });
    const read = vi.spyOn(api, "noteRead").mockResolvedValue("antigo");
    const write = vi.spyOn(api, "noteWrite").mockResolvedValue(undefined);
    render(<WidgetCanvas widgets={[newWidget("notes", [])]} onChange={vi.fn()} />);
    const box = await screen.findByDisplayValue("antigo");
    expect(read).toHaveBeenCalledWith("notes1");
    fireEvent.change(box, { target: { value: "novo texto" } });
    await vi.advanceTimersByTimeAsync(600);
    expect(write).toHaveBeenCalledWith("notes1", "novo texto");
    vi.useRealTimers();
  });

  it("alinha dois widgets selecionados com Shift", async () => {
    const a = { ...newWidget("cpu", []), x: 40, y: 40 };
    const b = { ...newWidget("ram", [a]), id: "ram2", x: 300, y: 200 };
    const onChange = vi.fn();
    render(<WidgetCanvas widgets={[a, b]} onChange={onChange} />);
    fireEvent.pointerDown(screen.getByTestId("widget-ram2"), { shiftKey: true, pointerId: 1 });
    await userEvent.click(screen.getByRole("button", { name: "Esquerda" }));
    const out = onChange.mock.calls[onChange.mock.calls.length - 1]![0];
    expect(out.map((w: { x: number }) => w.x)).toEqual([40, 40]);
  });
});
