import { invoke } from "@tauri-apps/api/core";
import { startTransition, useEffect, useEffectEvent, useState } from "react";
import "./App.css";

type WorkspaceStatus = "idle" | "working";
type AgentState = "working" | "waiting_input" | "idle";

type WorkspaceDefinition = {
  id: string;
  name: string;
  roots: string[];
};

type WorkspaceDraft = {
  id: string;
  name: string;
  rootsText: string;
};

type Summary = {
  totalWorkspaces: number;
  workingWorkspaces: number;
  activeSessions: number;
  waitingSessions: number;
};

type AgentSession = {
  sessionId: string;
  agentType: string;
  state: AgentState;
  turnState: string;
  lastEvent: string;
  lastActivitySecondsAgo: number;
  cwd: string;
  matchedRoot: string;
  currentCommand: string | null;
  heartbeatFresh: boolean;
};

type WorkspaceCard = {
  id: string;
  name: string;
  roots: string[];
  status: WorkspaceStatus;
  currentTask: string | null;
  activeAgentCount: number;
  lastActivitySecondsAgo: number;
  statusReason: string;
  sessions: AgentSession[];
};

type ActivityEvent = {
  workspaceName: string;
  sessionId: string;
  label: string;
  kind: "activity" | "stop" | "waiting";
  secondsAgo: number;
};

type DemoSnapshot = {
  generatedAt: number;
  rules: string[];
  summary: Summary;
  workspaces: WorkspaceCard[];
  events: ActivityEvent[];
};

function formatRelativeTime(seconds: number) {
  if (seconds < 60) {
    return `${seconds}s ago`;
  }

  const minutes = Math.floor(seconds / 60);
  if (minutes < 60) {
    return `${minutes}m ago`;
  }

  const hours = Math.floor(minutes / 60);
  return `${hours}h ago`;
}

function createWorkspaceDraft(): WorkspaceDraft {
  const id =
    typeof crypto !== "undefined" && "randomUUID" in crypto
      ? `workspace-${crypto.randomUUID()}`
      : `workspace-${Date.now()}`;

  return {
    id,
    name: "",
    rootsText: "",
  };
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
  const [snapshot, setSnapshot] = useState<DemoSnapshot | null>(null);
  const [drafts, setDrafts] = useState<WorkspaceDraft[]>([]);
  const [error, setError] = useState("");
  const [saveError, setSaveError] = useState("");
  const [isRefreshing, setIsRefreshing] = useState(false);
  const [isSaving, setIsSaving] = useState(false);

  const loadAll = useEffectEvent(async () => {
    setIsRefreshing(true);

    try {
      const [definitions, nextSnapshot] = await Promise.all([
        invoke<WorkspaceDefinition[]>("get_workspace_definitions"),
        invoke<DemoSnapshot>("get_demo_snapshot"),
      ]);

      startTransition(() => {
        setDrafts(draftsFromDefinitions(definitions));
        setSnapshot(nextSnapshot);
        setError("");
      });
    } catch (loadError) {
      setError(
        loadError instanceof Error
          ? loadError.message
          : "Failed to load workspace dashboard.",
      );
    } finally {
      setIsRefreshing(false);
    }
  });

  const refreshSnapshot = useEffectEvent(async () => {
    setIsRefreshing(true);

    try {
      const nextSnapshot = await invoke<DemoSnapshot>("get_demo_snapshot");
      startTransition(() => {
        setSnapshot(nextSnapshot);
        setError("");
      });
    } catch (refreshError) {
      setError(
        refreshError instanceof Error
          ? refreshError.message
          : "Failed to refresh snapshot.",
      );
    } finally {
      setIsRefreshing(false);
    }
  });

  useEffect(() => {
    void loadAll();
    const timer = window.setInterval(() => {
      void refreshSnapshot();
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
    setSaveError("");

    const definitions: WorkspaceDefinition[] = drafts.map((draft) => ({
      id: draft.id,
      name: draft.name,
      roots: draft.rootsText
        .split("\n")
        .map((root) => root.trim())
        .filter(Boolean),
    }));

    try {
      const savedDefinitions = await invoke<WorkspaceDefinition[]>(
        "save_workspace_definitions",
        { definitions },
      );
      const nextSnapshot = await invoke<DemoSnapshot>("get_demo_snapshot");

      startTransition(() => {
        setDrafts(draftsFromDefinitions(savedDefinitions));
        setSnapshot(nextSnapshot);
      });
    } catch (saveWorkspaceError) {
      setSaveError(
        saveWorkspaceError instanceof Error
          ? saveWorkspaceError.message
          : "Failed to save workspace definitions.",
      );
    } finally {
      setIsSaving(false);
    }
  }

  return (
    <main className="app-shell">
      <section className="hero-panel">
        <div className="hero-copy">
          <p className="eyebrow">Codex Hook Observer Demo</p>
          <h1>Workspace 工作调度中心</h1>
          <p className="hero-description">
            这个版本把 workspace 定义改成了可配置的目录集合。只要任一目录下
            的 Codex session 处于 <code>working</code>，整个 workspace
            就会进入“工作中”。
          </p>
        </div>

        <div className="hero-side">
          <button
            className="refresh-button"
            onClick={() => void refreshSnapshot()}
            type="button"
          >
            {isRefreshing ? "Refreshing..." : "Refresh"}
          </button>
          <p className="timestamp">
            {snapshot
              ? `Updated ${formatRelativeTime(
                  Math.max(0, Math.floor(Date.now() / 1000) - snapshot.generatedAt),
                )}`
              : "Loading..."}
          </p>
        </div>
      </section>

      {error ? <section className="error-banner">{error}</section> : null}

      <section className="summary-grid">
        <article className="summary-card">
          <span className="summary-label">Workspaces</span>
          <strong>{snapshot?.summary.totalWorkspaces ?? "-"}</strong>
        </article>
        <article className="summary-card">
          <span className="summary-label">Working</span>
          <strong>{snapshot?.summary.workingWorkspaces ?? "-"}</strong>
        </article>
        <article className="summary-card">
          <span className="summary-label">Active Codex Sessions</span>
          <strong>{snapshot?.summary.activeSessions ?? "-"}</strong>
        </article>
        <article className="summary-card">
          <span className="summary-label">Waiting Input</span>
          <strong>{snapshot?.summary.waitingSessions ?? "-"}</strong>
        </article>
      </section>

      <section className="content-grid">
        <div className="panel">
          <div className="panel-header">
            <div>
              <p className="panel-kicker">Workspace View</p>
              <h2>调度看板</h2>
            </div>
            <p className="panel-note">
              归属规则按 session <code>cwd</code> 对配置目录做前缀匹配。
              一旦命中任一根目录，这个 session 就属于该 workspace。
            </p>
          </div>

          <div className="workspace-list">
            {snapshot?.workspaces.map((workspace) => (
              <article className="workspace-card" key={workspace.id}>
                <header className="workspace-header">
                  <div>
                    <div className="workspace-title-row">
                      <h3>{workspace.name}</h3>
                      <span className={`status-pill status-${workspace.status}`}>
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
                  </div>
                  <div className="workspace-metrics">
                    <strong>{workspace.activeAgentCount}</strong>
                    <span>active</span>
                  </div>
                </header>

                <div className="workspace-meta">
                  <div>
                    <span className="meta-label">Current task</span>
                    <strong>{workspace.currentTask ?? "No active turn"}</strong>
                  </div>
                  <div>
                    <span className="meta-label">Last activity</span>
                    <strong>
                      {formatRelativeTime(workspace.lastActivitySecondsAgo)}
                    </strong>
                  </div>
                </div>

                <p className="workspace-reason">{workspace.statusReason}</p>

                <div className="session-list">
                  {workspace.sessions.map((session) => (
                    <div className="session-row" key={session.sessionId}>
                      <div className="session-head">
                        <div>
                          <strong>{session.sessionId}</strong>
                          <p>
                            {session.agentType} · {session.turnState}
                          </p>
                        </div>
                        <span className={`session-state state-${session.state}`}>
                          {session.state}
                        </span>
                      </div>
                      <p className="session-event">
                        {session.lastEvent} · {formatRelativeTime(session.lastActivitySecondsAgo)}
                      </p>
                      <p className="session-cwd">
                        cwd: <code>{session.cwd}</code>
                      </p>
                      <p className="session-cwd">
                        matched root: <code>{session.matchedRoot}</code>
                      </p>
                      {session.currentCommand ? (
                        <code className="session-command">
                          {session.currentCommand}
                        </code>
                      ) : (
                        <p className="session-waiting">
                          Waiting for the next user prompt.
                        </p>
                      )}
                    </div>
                  ))}
                </div>
              </article>
            ))}
          </div>
        </div>

        <aside className="sidebar">
          <section className="panel">
            <div className="panel-header">
              <div>
                <p className="panel-kicker">Workspace Config</p>
                <h2>目录定义</h2>
              </div>
              <p className="panel-note">
                一个 workspace 可绑定多个目录。每行一个路径。
              </p>
            </div>

            <div className="editor-list">
              {drafts.map((draft, index) => (
                <article className="editor-card" key={draft.id}>
                  <div className="editor-card-header">
                    <strong>Workspace {index + 1}</strong>
                    <button
                      className="ghost-button"
                      onClick={() =>
                        setDrafts((current) =>
                          current.filter((item) => item.id !== draft.id),
                        )
                      }
                      type="button"
                    >
                      Remove
                    </button>
                  </div>

                  <label className="field">
                    <span>Name</span>
                    <input
                      onChange={(event) =>
                        updateDraft(draft.id, { name: event.currentTarget.value })
                      }
                      placeholder="e.g. Core Platform"
                      value={draft.name}
                    />
                  </label>

                  <label className="field">
                    <span>Directories</span>
                    <textarea
                      onChange={(event) =>
                        updateDraft(draft.id, {
                          rootsText: event.currentTarget.value,
                        })
                      }
                      placeholder={"/projects/core\n/projects/shared/core-kit"}
                      rows={4}
                      value={draft.rootsText}
                    />
                  </label>
                </article>
              ))}
            </div>

            {saveError ? <p className="inline-error">{saveError}</p> : null}

            <div className="editor-actions">
              <button
                className="ghost-button"
                onClick={() =>
                  setDrafts((current) => [...current, createWorkspaceDraft()])
                }
                type="button"
              >
                Add Workspace
              </button>
              <button
                className="refresh-button"
                onClick={() => void saveWorkspaces()}
                type="button"
              >
                {isSaving ? "Saving..." : "Save Definitions"}
              </button>
            </div>
          </section>

          <section className="panel">
            <div className="panel-header">
              <div>
                <p className="panel-kicker">Rules</p>
                <h2>判定语义</h2>
              </div>
            </div>
            <div className="rule-list">
              {snapshot?.rules.map((rule) => (
                <p className="rule-item" key={rule}>
                  {rule}
                </p>
              ))}
            </div>
          </section>

          <section className="panel">
            <div className="panel-header">
              <div>
                <p className="panel-kicker">Recent Feed</p>
                <h2>事件流</h2>
              </div>
            </div>
            <div className="event-list">
              {snapshot?.events.map((event) => (
                <article className="event-item" key={`${event.sessionId}-${event.label}`}>
                  <span className={`event-dot event-${event.kind}`} />
                  <div>
                    <strong>{event.label}</strong>
                    <p>
                      {event.workspaceName} · {event.sessionId} ·{" "}
                      {formatRelativeTime(event.secondsAgo)}
                    </p>
                  </div>
                </article>
              ))}
            </div>
          </section>
        </aside>
      </section>
    </main>
  );
}

export default App;
