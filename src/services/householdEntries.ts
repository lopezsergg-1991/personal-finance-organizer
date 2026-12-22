import type { Household } from "../types/Household";
import type { Income } from "../types/Income";
import type { Expense } from "../types/Expense";

type FinancialEntry = Income | Expense;

function requireEntryName(value: string): string {
  const name = value.trim();
  if (!name) throw new Error("Name is required.");
  return name;
}

function requireValidOwner(household: Household, entry: FinancialEntry): void {
  if (entry.ownerType === "Household" && entry.ownerName === "Household") return;
  if (entry.ownerType === "Member" && household.members.includes(entry.ownerName)) return;
  throw new Error("Select a valid household member or Household as the owner.");
}

function validateEntry(household: Household, entry: FinancialEntry): FinancialEntry {
  const name = requireEntryName(entry.name);
  if (!Number.isFinite(entry.amount) || entry.amount <= 0) {
    throw new Error("Monthly amount must be greater than zero.");
  }
  requireValidOwner(household, entry);
  return { ...entry, name };
}

function validateIndex(index: number, length: number): void {
  if (!Number.isInteger(index) || index < 0 || index >= length) {
    throw new Error("This entry no longer exists.");
  }
}

export function addMember(household: Household, rawName: string): Household {
  const name = requireEntryName(rawName);
  if (name.toLowerCase() === "household") {
    throw new Error('"Household" is reserved for shared ownership.');
  }
  if (household.members.some(member => member.toLowerCase() === name.toLowerCase())) {
    throw new Error("A member with that name already exists.");
  }
  return { ...household, members: [...household.members, name] };
}

export function renameMember(household: Household, index: number, rawName: string): Household {
  validateIndex(index, household.members.length);
  const name = requireEntryName(rawName);
  if (name.toLowerCase() === "household") {
    throw new Error('"Household" is reserved for shared ownership.');
  }
  if (household.members.some((member, i) =>
    i !== index && member.toLowerCase() === name.toLowerCase()
  )) {
    throw new Error("A member with that name already exists.");
  }
  const formerName = household.members[index];
  return {
    ...household,
    members: household.members.map((member, i) => i === index ? name : member),
    incomes: household.incomes.map(income =>
      income.ownerType === "Member" && income.ownerName === formerName
        ? { ...income, ownerName: name } : income
    ),
    expenses: household.expenses.map(expense =>
      expense.ownerType === "Member" && expense.ownerName === formerName
        ? { ...expense, ownerName: name } : expense
    ),
  };
}

export function deleteMember(household: Household, index: number): Household {
  validateIndex(index, household.members.length);
  const member = household.members[index];
  const ownsIncome = household.incomes.some(item => item.ownerType === "Member" && item.ownerName === member);
  const ownsExpense = household.expenses.some(item => item.ownerType === "Member" && item.ownerName === member);
  if (ownsIncome || ownsExpense) {
    throw new Error("This member still owns income or expenses. Reassign or remove those entries first.");
  }
  return { ...household, members: household.members.filter((_, i) => i !== index) };
}

export function saveIncome(household: Household, entry: Income, index?: number): Household {
  const validated = validateEntry(household, entry) as Income;
  if (index !== undefined) validateIndex(index, household.incomes.length);
  return {
    ...household,
    incomes: index === undefined
      ? [...household.incomes, validated]
      : household.incomes.map((income, i) => i === index ? validated : income),
  };
}

export function deleteIncome(household: Household, index: number): Household {
  validateIndex(index, household.incomes.length);
  return { ...household, incomes: household.incomes.filter((_, i) => i !== index) };
}

export function saveExpense(household: Household, entry: Expense, index?: number): Household {
  const validated = validateEntry(household, entry) as Expense;
  if (index !== undefined) validateIndex(index, household.expenses.length);
  return {
    ...household,
    expenses: index === undefined
      ? [...household.expenses, validated]
      : household.expenses.map((expense, i) => i === index ? validated : expense),
  };
}

export function deleteExpense(household: Household, index: number): Household {
  validateIndex(index, household.expenses.length);
  return { ...household, expenses: household.expenses.filter((_, i) => i !== index) };
}
