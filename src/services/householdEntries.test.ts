import { describe, expect, it } from "vitest";
import type { Household } from "../types/Household";
import {
  addMember, renameMember, deleteMember,
  saveIncome, deleteIncome, saveExpense, deleteExpense,
} from "./householdEntries";

const base = (): Household => ({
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

describe("household entry updates", () => {
  it("renames a member and updates all financial ownership references", () => {
    const original = base();
    const updated = renameMember(original, 0, "Alexandra");
    expect(updated.members).toEqual(["Alexandra", "Sam"]);
    expect(updated.incomes[0].ownerName).toBe("Alexandra");
    expect(updated.expenses[0].ownerName).toBe("Alexandra");
    expect(updated.incomes[1].ownerName).toBe("Household");
    expect(updated.expenses[1].ownerName).toBe("Household");
    expect(original.members[0]).toBe("Alex");
    expect(original.incomes[0].ownerName).toBe("Alex");
  });

  it("trims names and rejects blank or duplicate members", () => {
    expect(addMember(base(), "  Taylor " ).members).toContain("Taylor");
    expect(() => addMember(base(), "alex")).toThrow(/already exists/);
    expect(() => renameMember(base(), 1, " ALEX ")).toThrow(/already exists/);
    expect(() => renameMember(base(), 0, " ")).toThrow(/required/);
    expect(() => addMember(base(), "Household")).toThrow(/reserved/);
  });

  it("prevents deletion of members who still own financial entries", () => {
    expect(() => deleteMember(base(), 0)).toThrow(/still owns/);
    expect(deleteMember(base(), 1).members).toEqual(["Alex"]);
  });

  it("edits income and expense without changing other entries", () => {
    const updatedIncome = saveIncome(base(), {
      name: "New salary", amount: 7000, ownerType: "Member", ownerName: "Sam",
    }, 0);
    expect(updatedIncome.incomes).toHaveLength(2);
    expect(updatedIncome.incomes[0].amount).toBe(7000);
    expect(updatedIncome.incomes[0].ownerName).toBe("Sam");
    expect(updatedIncome.incomes[1].name).toBe("Savings");

    const updatedExpense = saveExpense(updatedIncome, {
      name: "New rent", amount: 2400, ownerType: "Household", ownerName: "Household",
    }, 0);
    expect(updatedExpense.expenses).toHaveLength(2);
    expect(updatedExpense.expenses[0].ownerType).toBe("Household");
    expect(updatedExpense.expenses[1].name).toBe("Internet");
  });

  it("adds entries and deletes only the selected entries", () => {
    const incomeAdded = saveIncome(base(), {
      name: "Bonus", amount: 300, ownerType: "Household", ownerName: "Household",
    });
    expect(incomeAdded.incomes).toHaveLength(3);
    expect(deleteIncome(incomeAdded, 2).incomes).toEqual(base().incomes);
    const expenseAdded = saveExpense(base(), {
      name: "Gym", amount: 50, ownerType: "Member", ownerName: "Sam",
    });
    expect(expenseAdded.expenses).toHaveLength(3);
    expect(deleteExpense(expenseAdded, 2).expenses).toEqual(base().expenses);
  });

  it("rejects invalid amounts, unknown owners and missing records", () => {
    expect(() => saveIncome(base(), {
      name: "Invalid", amount: -20, ownerType: "Household", ownerName: "Household",
    })).toThrow(/greater than zero/);
    expect(() => saveExpense(base(), {
      name: "Invalid", amount: NaN, ownerType: "Member", ownerName: "Sam",
    })).toThrow(/greater than zero/);
    expect(() => saveExpense(base(), {
      name: "Invalid", amount: 10, ownerType: "Member", ownerName: "Missing",
    })).toThrow(/valid household member/);
    expect(() => deleteExpense(base(), 99)).toThrow(/no longer exists/);
    expect(() => renameMember(base(), -1, "Nobody")).toThrow(/no longer exists/);
  });
});
