import { createContext, useContext, type ReactNode } from "react";

const GraphiteContext = createContext(false);
export const useGraphite = () => useContext(GraphiteContext);

type AppShellProps = {
  graphite?: boolean;
  sidebar: ReactNode;
  content: ReactNode;
};

export function AppShell({ sidebar, content, graphite }: AppShellProps) {
  return (
    <GraphiteContext.Provider value={Boolean(graphite)}>
      <main className="app-shell" data-design={graphite ? "graphite" : undefined} aria-label="라이브러리 작업 공간">
        <div className="app-shell__workspace">
          {sidebar}
          <div className="app-shell__content">{content}</div>
        </div>
      </main>
    </GraphiteContext.Provider>
  );
}
