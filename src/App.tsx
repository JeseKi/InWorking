import { invoke } from "@tauri-apps/api/core";
import { useEffect, useEffectEvent, useState } from "react";
import "./App.css";

type WorkspaceDefinition = {
  id: string;
  name: string;
  roots: string[];
};

type WorkspaceCard = {
  id: string;
  name: string;
  roots: string[];
  status: "idle" | "working";
};

type DashboardState = {
  codexHooksReady: boolean;
  workspaces: WorkspaceCard[];
};

type WorkspaceDraft = {
  id: string;
  name: string;
  rootsText: string;
};

function createWorkspaceDraft(): WorkspaceDraft {
  const id =
    typeof crypto !== "undefined" && "randomUUID" in crypto
      ? `workspace-${crypto.randomUUID()}`
      : `workspace-${Date.now()}`;

  return { id, name: "", rootsText: "" };
}

function draftsFromDefinitions(
  definitions: WorkspaceDefinition[],
): WorkspaceDraft[] {
  return definitions.map((definition) => ({
    id: definition.id,
    name: definition.name,
    rootsText: definition.roots.join("\n"),
  }));
}

function App() {
  const [dashboard, setDashboard] = useState<DashboardState | null>(null);
  const [drafts, setDrafts] = useState<WorkspaceDraft[]>([]);
  const [error, setError] = useState("");
  const [isSaving, setIsSaving] = useState(false);
  const [isRefreshing, setIsRefreshing] = useState(false);

  const refreshDashboard = useEffectEvent(async () => {
    setIsRefreshing(true);

    try {
      const nextDashboard = await invoke<DashboardState>("get_dashboard_state");
      setDashboard(nextDashboard);
      setError("");
    } catch (loadError) {
      setError(
        loadError instanceof Error ? loadError.message : "加载失败",
      );
    } finally {
      setIsRefreshing(false);
    }
  });

  const loadInitialState = useEffectEvent(async () => {
    setIsRefreshing(true);

    try {
      const [definitions, nextDashboard] = await Promise.all([
        invoke<WorkspaceDefinition[]>("get_workspace_definitions"),
        invoke<DashboardState>("get_dashboard_state"),
      ]);

      setDrafts(draftsFromDefinitions(definitions));
      setDashboard(nextDashboard);
      setError("");
    } catch (loadError) {
      setError(
        loadError instanceof Error ? loadError.message : "加载失败",
      );
    } finally {
      setIsRefreshing(false);
    }
  });

  useEffect(() => {
    void loadInitialState();
    const timer = window.setInterval(() => {
      void refreshDashboard();
    }, 3000);

    return () => window.clearInterval(timer);
  }, []);

  function updateDraft(id: string, patch: Partial<WorkspaceDraft>) {
    setDrafts((current) =>
      current.map((draft) =>
        draft.id === id ? { ...draft, ...patch } : draft,
      ),
    );
  }

  async function saveWorkspaces() {
    setIsSaving(true);

    try {
      const definitions: WorkspaceDefinition[] = drafts.map((draft) => ({
        id: draft.id,
        name: draft.name,
        roots: draft.rootsText
          .split("\n")
          .map((root) => root.trim())
          .filter(Boolean),
      }));

      await invoke<WorkspaceDefinition[]>("save_workspace_definitions", {
        definitions,
      });
      await loadInitialState();
    } catch (saveError) {
      setError(
        saveError instanceof Error ? saveError.message : "保存失败",
      );
    } finally {
      setIsSaving(false);
    }
  }

  return (
    <main className="app-shell">
      <section className="toolbar">
        <div className="title-block">
          <h1>工作调度中心</h1>
          <span
            className={`status-badge ${
              dashboard?.codexHooksReady ? "status-working" : "status-idle"
            }`}
          >
            {dashboard?.codexHooksReady ? "Codex Hooks 已就绪" : "Codex Hooks 未就绪"}
          </span>
        </div>
        <div className="toolbar-actions">
          <button
            className="secondary-button"
            onClick={() => void refreshDashboard()}
            type="button"
          >
            {isRefreshing ? "刷新中..." : "刷新状态"}
          </button>
          <button
            className="secondary-button"
            onClick={() =>
              setDrafts((current) => [...current, createWorkspaceDraft()])
            }
            type="button"
          >
            新增工作区
          </button>
          <button
            className="primary-button"
            onClick={() => void saveWorkspaces()}
            type="button"
          >
            {isSaving ? "保存中..." : "保存"}
          </button>
        </div>
      </section>

      {error ? <section className="error-banner">{error}</section> : null}

      <section className="layout">
        <section className="panel">
          <h2>工作区</h2>
          <div className="workspace-list">
            {dashboard?.workspaces.map((workspace) => (
              <article className="workspace-card" key={workspace.id}>
                <div className="workspace-header">
                  <strong>{workspace.name}</strong>
                  <span className={`status-badge status-${workspace.status}`}>
                    {workspace.status === "working" ? "工作中" : "空闲"}
                  </span>
                </div>
                <div className="root-list">
                  {workspace.roots.map((root) => (
                    <code className="root-chip" key={root}>
                      {root}
                    </code>
                  ))}
                </div>
              </article>
            ))}
            {dashboard?.workspaces.length === 0 ? (
              <p className="empty-state">暂无工作区</p>
            ) : null}
          </div>
        </section>

        <section className="panel">
          <h2>编辑</h2>
          <div className="editor-list">
            {drafts.map((draft, index) => (
              <article className="editor-card" key={draft.id}>
                <div className="editor-header">
                  <strong>工作区 {index + 1}</strong>
                  <button
                    className="secondary-button danger-button"
                    onClick={() =>
                      setDrafts((current) =>
                        current.filter((item) => item.id !== draft.id),
                      )
                    }
                    type="button"
                  >
                    删除
                  </button>
                </div>

                <label className="field">
                  <span>名称</span>
                  <input
                    onChange={(event) =>
                      updateDraft(draft.id, { name: event.currentTarget.value })
                    }
                    value={draft.name}
                  />
                </label>

                <label className="field">
                  <span>目录</span>
                  <textarea
                    onChange={(event) =>
                      updateDraft(draft.id, {
                        rootsText: event.currentTarget.value,
                      })
                    }
                    rows={4}
                    value={draft.rootsText}
                  />
                </label>
              </article>
            ))}
          </div>
        </section>
      </section>
    </main>
  );
}

export default App;
