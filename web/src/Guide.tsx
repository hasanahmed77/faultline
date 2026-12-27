import { type Progress, STEPS } from "./guide.ts";

export function Guide({ progress, text }: { progress: Progress; text: string }) {
  return (
    <div className="guide">
      <ol aria-label="Steps">
        {STEPS.map((step, index) => {
          const state = index < progress ? "done" : index === progress ? "current" : "later";
          return (
            <li key={step} className={state} aria-current={state === "current" ? "step" : undefined}>
              {step}
              {state === "done" && <span aria-label="done"> ✓</span>}
            </li>
          );
        })}
      </ol>
      <p role="status" aria-label="What to do">
        {text}
      </p>
    </div>
  );
}
