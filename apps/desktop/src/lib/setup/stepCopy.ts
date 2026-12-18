// The words of each guided setup step, as in the onboarding mocks: the question it asks, the
// sentence under it, and what its main button says.
export interface StepCopy {
  /** The step's heading: a question where the step asks one. */
  title: string;
  /** One or two sentences under the heading. */
  lede: string;
  /** The main button when another step follows. */
  go: string;
  /** The words for "I don't have any" where the step has its own ("We rent"). */
  none?: string;
}

export const STEP_COPY: Record<string, StepCopy> = {
  accounts: {
    title: "Add your accounts",
    lede: "Connect your banks and Golden keeps everything up to date by itself. Statements fill in older history or banks that can't connect.",
    go: "Continue",
  },
  banks: {
    title: "Add your accounts",
    lede: "Connect your banks and Golden keeps everything up to date by itself. Statements fill in older history or banks that can't connect.",
    go: "Continue",
  },
  investments: {
    title: "Investments and retirement",
    lede: "Brokerage, 401(k), IRA and HSA statements. A year of history is plenty, and everything stays on this computer.",
    go: "Continue",
  },
  loans: {
    title: "Loans and mortgage",
    lede: "Mortgage, car and student loan statements, so net worth counts what you owe.",
    go: "Continue",
  },
  pay: {
    title: "Is this your pay?",
    lede: "Golden found money coming in on a regular schedule. Check what is pay, so the budget and the plan start from your real income.",
    go: "Yes, that is our pay",
    none: "I have no regular pay",
  },
  bills: {
    title: "Bills and subscriptions",
    lede: "Everything that comes back on a schedule, from the mortgage to a $5 app. Golden reminds you before each one is due. Mark any you mean to cancel and it shows what that saves.",
    go: "Keep these",
  },
  spending: {
    title: "Where most of it goes",
    lede: "Golden sorted your transactions into groups. The biggest ones are worth a look. The rest can wait.",
    go: "These look right",
  },
  transfers: {
    title: "Money you move between accounts",
    lede: "These are transfers, not spending. Tell Golden what each one is for, so card payments aren't counted twice and saving shows up as saving.",
    go: "These look right",
  },
  household: {
    title: "Who is in your household?",
    lede: "Add birth years so the plan knows how long the money has to last.",
    go: "That's us",
    none: "It's just me",
  },
  home: {
    title: "Your home",
    lede: "Add what the home is worth and check the loan, so net worth and the plan include it.",
    go: "Continue",
    none: "We rent",
  },
};

/** The main button on the last step of a stage. */
export const FINISH = ["", "See what Golden found", "Finish stage 2", "See your plan"];

/** How far through the current stage the bar is filled, 0 to 1, from the step being shown. */
export const stageFill = (at: number, steps: number) => (steps > 0 ? Math.min(1, ((Math.max(0, at) + 1) / steps) * 0.9) : 0);
