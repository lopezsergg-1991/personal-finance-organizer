import { act, createElement } from "react";
import { createRoot, type Root } from "react-dom/client";
import { afterEach, beforeEach, describe, expect, it } from "vitest";
import App from "./App";
import { loadHousehold, saveHousehold } from "./services/householdStorage";
import type { Household } from "./types/Household";

(globalThis as typeof globalThis & {
  IS_REACT_ACT_ENVIRONMENT?: boolean;
}).IS_REACT_ACT_ENVIRONMENT = true;

const initialHousehold = (): Household => ({
  name: "Demo Household",
  members: ["Alex", "Sam"],
  incomes: [
    { name: "Salary", amount: 6000, ownerType: "Member", ownerName: "Alex" },
    { name: "Savings", amount: 250, ownerType: "Household", ownerName: "Household" },
  ],
  expenses: [
    { name: "Rent", amount: 2200, ownerType: "Member", ownerName: "Alex" },
    { name: "Internet", amount: 90, ownerType: "Household", ownerName: "Household" },
  ],
});

describe("onboarding entry editing and deletion", () => {
  let container: HTMLDivElement;
  let root: Root;

  beforeEach(() => {
    localStorage.clear();
    saveHousehold(initialHousehold());
    container = document.createElement("div");
    document.body.appendChild(container);
    root = createRoot(container);
    act(() => root.render(createElement(App)));
  });

  afterEach(() => {
    act(() => root.unmount());
    container.remove();
    localStorage.clear();
  });

  function button(label: string): HTMLButtonElement {
    const found = Array.from(container.querySelectorAll("button")).find(
      element => element.textContent?.trim() === label || element.getAttribute("aria-label") === label
    );
    expect(found, `Button not found: ${label}`).toBeDefined();
    return found!;
  }

  function click(label: string) {
    act(() => button(label).click());
  }

  function setInput(placeholder: string, value: string) {
    const input = Array.from(container.querySelectorAll("input")).find(
      el => el.placeholder === placeholder
    );
    expect(input, `Input not found: ${placeholder}`).toBeDefined();
    const setter = Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, "value")?.set;
    act(() => {
      setter?.call(input, value);
      input!.dispatchEvent(new Event("input", { bubbles: true }));
    });
  }

  function setOwner(owner: string) {
    const select = container.querySelector("select");
    expect(select).not.toBeNull();
    act(() => {
      select!.value = owner;
      select!.dispatchEvent(new Event("change", { bubbles: true }));
    });
  }

  it("renames a member via the UI and preserves ownership across storage", () => {
    click("Edit Members");
    click("Edit member Alex");
    setInput("Member Name", "Alexandra");
    click("Save Member");

    expect(container.textContent).toContain("Alexandra");
    expect(loadHousehold()?.members).toEqual(["Alexandra", "Sam"]);
    expect(loadHousehold()?.incomes[0].ownerName).toBe("Alexandra");
    expect(loadHousehold()?.expenses[0].ownerName).toBe("Alexandra");
    expect(loadHousehold()?.incomes[1].ownerName).toBe("Household");
  });

  it("blocks deletion of a member with financial entries and displays a useful error", () => {
    click("Edit Members");
    click("Delete member Alex");
    expect(container.querySelector('[role="alert"]')?.textContent).toMatch(/owns income or expenses/);
    expect(loadHousehold()?.members).toEqual(["Alex", "Sam"]);
  });

  it("cancels member edits without changing the household", () => {
    click("Edit Members");
    click("Edit member Alex");
    setInput("Member Name", "Different");
    click("Cancel Edit");
    expect(loadHousehold()).toEqual(initialHousehold());
    expect(container.textContent).toContain("Alex");
  });

  it("edits income fields and expense fields, preserving other records", () => {
    click("View Income");
    click("Edit income Salary");
    setInput("Income Source", "Updated Salary");
    setInput("Monthly Amount", "7200");
    setOwner("Sam");
    click("Save Income");
    expect(loadHousehold()?.incomes[0]).toEqual({
      name: "Updated Salary", amount: 7200, ownerType: "Member", ownerName: "Sam",
    });
    expect(loadHousehold()?.incomes[1].name).toBe("Savings");

    click("Back to Overview");
    click("View Expenses");
    click("Edit expense Rent");
    setInput("Expense Name", "Updated Rent");
    setInput("Monthly Amount", "2450");
    setOwner("Household");
    click("Save Expense");
    expect(loadHousehold()?.expenses[0]).toEqual({
      name: "Updated Rent", amount: 2450, ownerType: "Household", ownerName: "Household",
    });
    expect(loadHousehold()?.expenses[1].name).toBe("Internet");
  });

  it("requires an explicit in-app confirmation before removing an expense", () => {
    click("View Expenses");
    click("Delete expense Rent");
    expect(container.textContent).toContain("Delete this expense?");
    expect(loadHousehold()?.expenses).toHaveLength(2);

    click("Cancel Delete");
    expect(loadHousehold()?.expenses).toHaveLength(2);
    expect(container.textContent).not.toContain("Delete this expense?");

    click("Delete expense Rent");
    click("Confirm delete expense Rent");
    expect(loadHousehold()?.expenses.map(x => x.name)).toEqual(["Internet"]);
  });

  it("can confirm deletion of a selected income without affecting others", () => {
    click("View Income");
    click("Delete income Salary");
    expect(loadHousehold()?.incomes).toHaveLength(2);
    click("Confirm delete income Salary");
    expect(loadHousehold()?.incomes.map(x => x.name)).toEqual(["Savings"]);
  });

  it("allows deleting an unreferenced member after in-app confirmation", () => {
    click("Edit Members");
    click("Delete member Sam");
    expect(loadHousehold()?.members).toEqual(["Alex", "Sam"]);
    click("Confirm delete member Sam");
    expect(loadHousehold()?.members).toEqual(["Alex"]);
  });

  it("shows validation errors rather than saving invalid income", () => {
    click("View Income");
    click("Edit income Salary");
    setInput("Monthly Amount", "-5");
    click("Save Income");
    expect(container.querySelector('[role="alert"]')?.textContent).toMatch(/greater than zero/);
    expect(loadHousehold()?.incomes[0].amount).toBe(6000);
  });
});
