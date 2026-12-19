import { Titlebar } from "./components/Titlebar";

export function App() {
  return (
    <div className="flex h-screen w-screen flex-col bg-[#f5f5f7] text-[#1d1d1f]">
      <Titlebar />
      <main className="flex flex-1 flex-col items-center justify-center bg-[#ffffff] p-8">
        <div className="w-full max-w-lg rounded-xl border border-[#e5e5ea] bg-[#f5f5f7] p-6">
          <div className="mb-3 flex items-baseline justify-between">
            <h1 className="text-lg font-semibold tracking-[-0.02em] text-[#1d1d1f]">
              Renamify
            </h1>
            <span className="font-mono text-xs text-[#6e6e73]">v0.1.0</span>
          </div>
          <p className="mb-4 text-sm leading-relaxed text-[#424245]">
            Milestone 1 application shell is ready. Core renaming, scanning,
            recovery, and the full workspace UI will be added in Milestones 2–4.
          </p>
          <div className="rounded-lg border border-[#e5e5ea] bg-[#ffffff] px-3 py-2 font-mono text-xs text-[#1d1d1f]">
            <div className="flex justify-between py-0.5">
              <span>001_project_notes.md</span>
              <span className="text-[#6e6e73]">12.4 KB</span>
            </div>
            <div className="flex justify-between py-0.5">
              <span>010_release_plan.md</span>
              <span className="text-[#6e6e73]">108.9 KB</span>
            </div>
          </div>
        </div>
      </main>
    </div>
  );
}

export default App;
