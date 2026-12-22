import { useEffect, useState } from "react";
import type { Household } from "./types/Household";
import type { Income } from "./types/Income";
import type { Expense } from "./types/Expense";
import { loadHousehold, saveHousehold } from "./services/householdStorage";
import "./App.css";
import { getCurrentOnboardingStep } from "./services/onboarding";
import { getNextStep, getOverviewStep, getPreviousStep } from "./services/navigation";
import type { OnboardingStep } from "./types/OnboardingStep";
import {
  addMember, renameMember, deleteMember,
  saveIncome, deleteIncome, saveExpense, deleteExpense,
} from "./services/householdEntries";

function App() {
  const [householdName, setHouseholdName] = useState("");
  const [household, setHousehold] = useState<Household | null>(null);

  const [step, setStep] = useState<OnboardingStep>("overview");

  const [memberName, setMemberName] = useState("");
  const [editingMember, setEditingMember] = useState<number | null>(null);
  const [memberError, setMemberError] = useState("");

  const [incomeName, setIncomeName] = useState("");
  const [incomeAmount, setIncomeAmount] = useState("");
  const [incomeOwner, setIncomeOwner] = useState("Household");
  const [editingIncome, setEditingIncome] = useState<number | null>(null);
  const [incomeError, setIncomeError] = useState("");

  const [expenseName, setExpenseName] = useState("");
  const [expenseAmount, setExpenseAmount] = useState("");
  const [expenseOwner, setExpenseOwner] = useState("Household");
  const [editingExpense, setEditingExpense] = useState<number | null>(null);
  const [expenseError, setExpenseError] = useState("");

  useEffect(() => {
    const existingHousehold = loadHousehold();

    if (existingHousehold) {
      setHousehold({
        ...existingHousehold,
        expenses: existingHousehold.expenses ?? [],
      });
    }
  }, []);

  useEffect(() => {
    if (household) {
      saveHousehold(household);
    }
  }, [household]);

  const handleReset = () => {
    localStorage.clear();
    window.location.reload();
  };

  const handleContinue = () => {
    if (!householdName.trim()) {
      return;
    }

    if (household) {
      setHousehold({ ...household, name: householdName.trim() });
    } else {
      setHousehold({
        name: householdName.trim(),
        members: [],
        incomes: [],
        expenses: [],
      });
    }
    setStep("members");
  };

  const handleSaveMember = () => {
    if (!household) return;
    try {
      const updated = editingMember === null
        ? addMember(household, memberName)
        : renameMember(household, editingMember, memberName);
      setHousehold(updated);
      setMemberName("");
      setEditingMember(null);
      setMemberError("");
    } catch (error) {
      setMemberError((error as Error).message);
    }
  };

  const handleEditMember = (index: number) => {
    if (!household) return;
    setEditingMember(index);
    setMemberName(household.members[index]);
    setMemberError("");
  };

  const handleDeleteMember = (index: number) => {
    if (!household) return;
    try {
      // Check ownership before asking for confirmation.
      const updated = deleteMember(household, index);
      if (!window.confirm(`Delete member "${household.members[index]}"?`)) return;
      setHousehold(updated);
      setEditingMember(null);
      setMemberName("");
      setMemberError("");
    } catch (error) {
      setMemberError((error as Error).message);
    }
  };

  const handleSaveIncome = () => {
    if (!household) return;
    try {
      const entry: Income = {
        name: incomeName,
        amount: Number(incomeAmount),
        ownerType: incomeOwner === "Household" ? "Household" : "Member",
        ownerName: incomeOwner,
      };
      setHousehold(saveIncome(household, entry, editingIncome ?? undefined));
      setIncomeName("");
      setIncomeAmount("");
      setIncomeOwner("Household");
      setEditingIncome(null);
      setIncomeError("");
    } catch (error) {
      setIncomeError((error as Error).message);
    }
  };

  const handleEditIncome = (index: number) => {
    if (!household) return;
    const entry = household.incomes[index];
    setEditingIncome(index);
    setIncomeName(entry.name);
    setIncomeAmount(String(entry.amount));
    setIncomeOwner(entry.ownerName);
    setIncomeError("");
  };

  const handleDeleteIncome = (index: number) => {
    if (!household || !window.confirm(`Delete income "${household.incomes[index].name}"?`)) return;
    try {
      setHousehold(deleteIncome(household, index));
      setIncomeName("");
      setIncomeAmount("");
      setIncomeOwner("Household");
      setEditingIncome(null);
      setIncomeError("");
    } catch (error) {
      setIncomeError((error as Error).message);
    }
  };

  const handleSaveExpense = () => {
    if (!household) return;
    try {
      const entry: Expense = {
        name: expenseName,
        amount: Number(expenseAmount),
        ownerType: expenseOwner === "Household" ? "Household" : "Member",
        ownerName: expenseOwner,
      };
      setHousehold(saveExpense(household, entry, editingExpense ?? undefined));
      setExpenseName("");
      setExpenseAmount("");
      setExpenseOwner("Household");
      setEditingExpense(null);
      setExpenseError("");
    } catch (error) {
      setExpenseError((error as Error).message);
    }
  };

  const handleEditExpense = (index: number) => {
    if (!household) return;
    const entry = household.expenses[index];
    setEditingExpense(index);
    setExpenseName(entry.name);
    setExpenseAmount(String(entry.amount));
    setExpenseOwner(entry.ownerName);
    setExpenseError("");
  };

  const handleDeleteExpense = (index: number) => {
    if (!household || !window.confirm(`Delete expense "${household.expenses[index].name}"?`)) return;
    try {
      setHousehold(deleteExpense(household, index));
      setExpenseName("");
      setExpenseAmount("");
      setExpenseOwner("Household");
      setEditingExpense(null);
      setExpenseError("");
    } catch (error) {
      setExpenseError((error as Error).message);
    }
  };

  const handleContinueSetup = () => {
    if (household) {
      const nextStep = getCurrentOnboardingStep(household);
      if (nextStep !== "complete") setStep(nextStep);
    }
  };

  const goBack = () => {
    // Make the saved household name available when returning to its edit screen.
    if (step === "members" && household) setHouseholdName(household.name);
    setStep(getPreviousStep(step));
  };
  const goForward = () => setStep(getNextStep(step));
  const goToOverview = () => setStep(getOverviewStep(step));

  if (step === "expenses" && household) {
    return (
      <main className="container">
        <h1>{household.name}</h1>

        <h2>Add Expenses</h2>

        <input
          type="text"
          placeholder="Expense Name"
          value={expenseName}
          onChange={(e) => setExpenseName(e.target.value)}
        />

        <br />

        <input
          type="number"
          placeholder="Monthly Amount"
          value={expenseAmount}
          onChange={(e) => setExpenseAmount(e.target.value)}
        />

        <br />

        <select
          value={expenseOwner}
          onChange={(e) => setExpenseOwner(e.target.value)}
        >
          <option value="Household">
            Household
          </option>

          {household.members.map((member) => (
            <option
              key={member}
              value={member}
            >
              {member}
            </option>
          ))}
        </select>

        <br />

        <button onClick={handleSaveExpense}>
          {editingExpense === null ? "Add Expense" : "Save Expense"}
        </button>
        {editingExpense !== null && (
          <button onClick={() => {
            setEditingExpense(null);
            setExpenseName("");
            setExpenseAmount("");
            setExpenseOwner("Household");
            setExpenseError("");
          }}>Cancel Edit</button>
        )}
        {expenseError && <p role="alert">{expenseError}</p>}

        <div style={{ marginTop: "24px" }}>
          {household.expenses.map((expense, index) => (
            <div key={index}>
              <p>✅ {expense.name}{" - "}${expense.amount}{" - "}{expense.ownerName}</p>
              <button onClick={() => handleEditExpense(index)} aria-label={`Edit expense ${expense.name}`}>Edit</button>
              <button onClick={() => handleDeleteExpense(index)} aria-label={`Delete expense ${expense.name}`}>Delete</button>
            </div>
          ))}
        </div>

        <br />

        <button onClick={goForward}>Continue</button>
        <button onClick={goBack}>Back</button>
        <button onClick={goToOverview}>Back to Overview</button>
      </main>
    );
  }

  if (step === "income" && household) {
    return (
      <main className="container">
        <h1>{household.name}</h1>

        <h2>Add Income</h2>

        <input
          type="text"
          placeholder="Income Source"
          value={incomeName}
          onChange={(e) => setIncomeName(e.target.value)}
        />

        <br />

        <input
          type="number"
          placeholder="Monthly Amount"
          value={incomeAmount}
          onChange={(e) => setIncomeAmount(e.target.value)}
        />

        <br />

        <select
          value={incomeOwner}
          onChange={(e) => setIncomeOwner(e.target.value)}
        >
          <option value="Household">
            Household
          </option>

          {household.members.map((member) => (
            <option
              key={member}
              value={member}
            >
              {member}
            </option>
          ))}
        </select>

        <br />

        <button onClick={handleSaveIncome}>
          {editingIncome === null ? "Add Income" : "Save Income"}
        </button>
        {editingIncome !== null && (
          <button onClick={() => {
            setEditingIncome(null);
            setIncomeName("");
            setIncomeAmount("");
            setIncomeOwner("Household");
            setIncomeError("");
          }}>Cancel Edit</button>
        )}
        {incomeError && <p role="alert">{incomeError}</p>}

        <div style={{ marginTop: "24px" }}>
          {household.incomes.map((income, index) => (
            <div key={index}>
              <p>✅ {income.name}{" - "}${income.amount}{" - "}{income.ownerName}</p>
              <button onClick={() => handleEditIncome(index)} aria-label={`Edit income ${income.name}`}>Edit</button>
              <button onClick={() => handleDeleteIncome(index)} aria-label={`Delete income ${income.name}`}>Delete</button>
            </div>
          ))}
        </div>

        <br />

        <button onClick={goForward} disabled={household.incomes.length === 0}>
          Continue
        </button>
        <button onClick={goBack}>Back</button>
        <button onClick={goToOverview}>Back to Overview</button>
      </main>
    );
  }

  if (step === "members" && household) {
    return (
      <main className="container">
        <h1>{household.name}</h1>

        <h2>Add Members</h2>

        <input
          type="text"
          placeholder="Member Name"
          value={memberName}
          onChange={(e) => setMemberName(e.target.value)}
        />

        <br />

        <button onClick={handleSaveMember}>
          {editingMember === null ? "Add Member" : "Save Member"}
        </button>
        {editingMember !== null && (
          <button onClick={() => {
            setEditingMember(null);
            setMemberName("");
            setMemberError("");
          }}>Cancel Edit</button>
        )}
        {memberError && <p role="alert">{memberError}</p>}

        <div style={{ marginTop: "24px" }}>
          {household.members.map((member, index) => (
            <div key={index}>
              <p>✅ {member}</p>
              <button onClick={() => handleEditMember(index)} aria-label={`Edit member ${member}`}>Edit</button>
              <button onClick={() => handleDeleteMember(index)} aria-label={`Delete member ${member}`}>Delete</button>
            </div>
          ))}
        </div>

        <br />

        <button onClick={goForward} disabled={household.members.length === 0}>
          Continue
        </button>
        <button onClick={goBack}>Back</button>
        <button onClick={goToOverview}>Back to Overview</button>
      </main>
    );
  }

  if (household && step === "overview") {
    return (
      <main className="container">
        <h1>{household.name}</h1>

        <h2>Getting Started</h2>

        <div>
          <p>✅ Household Created</p>

          <p>
            {household.members.length > 0
              ? "✅ Add Members"
              : "⬜ Add Members"}
          </p>

          <p>
            {household.incomes.length > 0
              ? "✅ Add Income"
              : "⬜ Add Income"}
          </p>

          <p>
            {household.expenses.length > 0
              ? "✅ Add Expenses"
              : "⬜ Add Expenses"}
          </p>

          <p>⬜ Complete First Review</p>

          <br />

          <button onClick={handleContinueSetup} disabled={getCurrentOnboardingStep(household) === "complete"}>
            Continue Setup
          </button>

          <br /><br />

          <button onClick={() => { setHouseholdName(household.name); setStep("household"); }}>Edit Household Name</button>
          <button onClick={() => setStep("members")}>Edit Members</button>
          <button onClick={() => setStep("income")}>View Income</button>
          <button onClick={() => setStep("expenses")}>View Expenses</button>

          <br /><br />

          <button onClick={handleReset}>
            Reset Development Data
          </button>
        </div>
      </main>
    );
  }

  return (
    <main className="container">
      <h1>Personal Finance Organizer</h1>

      <h2>{household ? "Edit Household Name" : "Welcome"}</h2>

      <p>{household ? "Update the household name without losing your financial data." : "Let\'s create your household."}</p>

      <div>
        <label>Household Name</label>

        <br />

        <input
          type="text"
          placeholder="Enter household name"
          value={householdName}
          onChange={(e) => setHouseholdName(e.target.value)}
        />

        <br />

        <button onClick={handleContinue}>
          {household ? "Save and Continue" : "Continue"}
        </button>
        {household && <button onClick={goToOverview}>Back to Overview</button>}
      </div>
    </main>
  );
}

export default App;
