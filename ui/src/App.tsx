import { useCallback, useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { getCurrentWebview } from "@tauri-apps/api/webview";
import { DownloadView } from "./components/DownloadView";
import {
  ClaudeSparkIcon,
  DownloadIcon,
  InstallIcon,
  LogsIcon,
  TrashIcon,
} from "./components/Icons";
import { InstallView } from "./components/InstallView";
import { LogsView } from "./components/LogsView";
import { UninstallView } from "./components/UninstallView";
import { t } from "./i18n";
import {
  parseStructuredError,
  type AppBootstrap,
  type DeploymentStepEvent,
  type DownloadProgressEvent,
  type DownloadResult,
  type InspectedPackage,
  type InstallRequest,
  type InstallResult,
  type Language,
  type LogFileEntry,
  type NavTab,
  type PortableConfig,
  type StructuredError,
  type ThemeMode,
  type UninstallInventory,
  type UninstallRequest,
  type UninstallResult,
} from "./types";

export function App() {
  const [bootstrap, setBootstrap] = useState<AppBootstrap | null>(null);
  const [config, setConfig] = useState<PortableConfig>({
    language: "zh-CN",
    theme: "system",
    last_drive: null,
  });
  const [tab, setTab] = useState<NavTab>("install");
  const [selectedPkg, setSelectedPkg] = useState<InspectedPackage | null>(null);
  const [detectError, setDetectError] = useState<string | null>(null);
  const [selectedDrive, setSelectedDrive] = useState<string>("C:\\");

  const [installBusy, setInstallBusy] = useState(false);
  const [installSteps, setInstallSteps] = useState<DeploymentStepEvent[]>([]);
  const [installResult, setInstallResult] = useState<InstallResult | null>(null);
  const [installError, setInstallError] = useState<StructuredError | null>(null);

  const [downloadBusy, setDownloadBusy] = useState(false);
  const [downloadProgress, setDownloadProgress] = useState<DownloadProgressEvent | null>(null);
  const [downloadResult, setDownloadResult] = useState<DownloadResult | null>(null);
  const [downloadError, setDownloadError] = useState<StructuredError | null>(null);

  const [inventory, setInventory] = useState<UninstallInventory | null>(null);
  const [uninstallBusy, setUninstallBusy] = useState(false);
  const [uninstallSteps, setUninstallSteps] = useState<DeploymentStepEvent[]>([]);
  const [uninstallResult, setUninstallResult] = useState<UninstallResult | null>(null);
  const [uninstallError, setUninstallError] = useState<StructuredError | null>(null);

  const [logs, setLogs] = useState<LogFileEntry[]>([]);
  const [selectedLogName, setSelectedLogName] = useState<string | null>(null);
  const [selectedLogContent, setSelectedLogContent] = useState<string>("");

  const lang = config.language;
  const s = t(lang);

  const loadBootstrap = useCallback(async () => {
    const data = await invoke<AppBootstrap>("get_app_bootstrap");
    setBootstrap(data);
    setConfig(data.config);
    setSelectedPkg(data.detected_package);
    setDetectError(data.detect_error);
    const defaultDrive =
      data.config.last_drive ??
      data.host.drives.find((d) => d.is_fixed && d.file_system.toUpperCase() === "NTFS")?.root ??
      "C:\\";
    setSelectedDrive(defaultDrive);
  }, []);

  const refreshInventory = useCallback(async (l: Language) => {
    const inv = await invoke<UninstallInventory>("get_uninstall_inventory", { lang: l });
    setInventory(inv);
  }, []);

  const refreshLogs = useCallback(async () => {
    const entries = await invoke<LogFileEntry[]>("list_logs");
    setLogs(entries);
  }, []);

  useEffect(() => {
    loadBootstrap();
  }, [loadBootstrap]);

  useEffect(() => {
    const root = document.documentElement;
    const apply = (mode: ThemeMode) => {
      if (mode === "dark") {
        root.classList.add("dark");
      } else if (mode === "light") {
        root.classList.remove("dark");
      } else {
        const prefersDark = window.matchMedia("(prefers-color-scheme: dark)").matches;
        root.classList.toggle("dark", prefersDark);
      }
    };
    apply(config.theme);
    if (config.theme !== "system") return;
    const mq = window.matchMedia("(prefers-color-scheme: dark)");
    const listener = () => apply("system");
    mq.addEventListener("change", listener);
    return () => mq.removeEventListener("change", listener);
  }, [config.theme]);

  useEffect(() => {
    const unlistenDeploy = listen<DeploymentStepEvent>("deploy://progress", (event) => {
      if (tab === "uninstall") {
        setUninstallSteps((prev) => [...prev, event.payload]);
      } else {
        setInstallSteps((prev) => [...prev, event.payload]);
      }
    });
    const unlistenDownload = listen<DownloadProgressEvent>("download://progress", (event) => {
      setDownloadProgress(event.payload);
    });
    const unlistenDrop = getCurrentWebview().onDragDropEvent(async (event) => {
      if (event.payload.type === "drop" && event.payload.paths.length > 0) {
        const target = event.payload.paths.find((p) => {
          const lower = p.toLowerCase();
          return lower.endsWith(".msix") || lower.endsWith(".msixbundle");
        });
        if (target) {
          setTab("install");
          try {
            const inspected = await invoke<InspectedPackage>("inspect_package", {
              path: target,
              lang,
            });
            setSelectedPkg(inspected);
            setDetectError(null);
          } catch (err) {
            setDetectError(parseStructuredError(err).message);
          }
        }
      }
    });
    return () => {
      unlistenDeploy.then((fn) => fn());
      unlistenDownload.then((fn) => fn());
      unlistenDrop.then((fn) => fn());
    };
  }, [lang, tab]);

  const saveConfig = async (next: PortableConfig) => {
    setConfig(next);
    try {
      await invoke("update_config", { config: next });
    } catch {
      // ignore non-fatal config persist errors in read-only edge cases
    }
  };

  const handleInspectPackage = async (path: string) => {
    try {
      const inspected = await invoke<InspectedPackage>("inspect_package", { path, lang });
      setSelectedPkg(inspected);
      setDetectError(null);
    } catch (err) {
      setDetectError(parseStructuredError(err).message);
    }
  };

  const handleInstall = async (req: InstallRequest) => {
    setInstallBusy(true);
    setInstallSteps([]);
    setInstallResult(null);
    setInstallError(null);
    try {
      if (req.drive && req.drive !== config.last_drive) {
        await saveConfig({ ...config, last_drive: req.drive });
      }
      const res = await invoke<InstallResult>("start_install", { request: req });
      setInstallResult(res);
      await loadBootstrap();
      return res;
    } catch (err) {
      const parsed = parseStructuredError(err);
      setInstallError(parsed);
      throw err;
    } finally {
      setInstallBusy(false);
    }
  };

  const handleDownload = async (arch: string, force: boolean) => {
    setDownloadBusy(true);
    setDownloadProgress(null);
    setDownloadResult(null);
    setDownloadError(null);
    try {
      const res = await invoke<DownloadResult>("start_download", { arch, force, lang });
      setDownloadResult(res);
      await loadBootstrap();
    } catch (err) {
      setDownloadError(parseStructuredError(err));
    } finally {
      setDownloadBusy(false);
    }
  };

  const handleCancelDownload = async () => {
    await invoke("cancel_download");
  };

  const handleUninstall = async (req: UninstallRequest) => {
    setUninstallBusy(true);
    setUninstallSteps([]);
    setUninstallResult(null);
    setUninstallError(null);
    try {
      const res = await invoke<UninstallResult>("start_uninstall", { request: req });
      setUninstallResult(res);
      await refreshInventory(lang);
      await loadBootstrap();
    } catch (err) {
      setUninstallError(parseStructuredError(err));
    } finally {
      setUninstallBusy(false);
    }
  };

  const handleSelectLog = async (name: string) => {
    setSelectedLogName(name);
    const content = await invoke<string>("read_log", { name, lang });
    setSelectedLogContent(content);
  };

  if (!bootstrap) {
    return (
      <div className="h-full flex items-center justify-center text-sm text-[var(--claude-muted)]">
        Loading Claude Offline...
      </div>
    );
  }

  return (
    <div className="min-h-full flex flex-col">
      {/* Top Bar */}
      <header className="border-b border-[var(--claude-border)] bg-[var(--claude-surface)]/85 backdrop-blur px-5 py-3 flex items-center justify-between gap-4">
        <div className="flex items-center gap-3">
          <ClaudeSparkIcon className="w-8 h-8 text-[var(--claude-accent)]" />
          <div>
            <div className="flex items-center gap-2">
              <h1 className="text-sm font-semibold tracking-tight">{s.appTitle}</h1>
              {bootstrap.host.portable_paths.read_only_mode && (
                <span
                  title={s.readOnlyTip}
                  className="px-2 py-0.5 rounded-full text-[11px] font-medium bg-amber-500/15 text-amber-700 dark:text-amber-300"
                >
                  {s.readOnlyBadge}
                </span>
              )}
            </div>
            <p className="text-[11px] text-[var(--claude-muted)]">{s.appSubtitle}</p>
          </div>
        </div>

        <div className="flex items-center gap-2">
          <button
            type="button"
            onClick={() =>
              saveConfig({ ...config, language: lang === "zh-CN" ? "en-US" : "zh-CN" })
            }
            className="px-2.5 py-1 rounded-lg text-xs border border-[var(--claude-border)] hover:bg-[var(--claude-surface-subtle)] transition"
          >
            {lang === "zh-CN" ? "EN" : "中文"}
          </button>
          <select
            value={config.theme}
            onChange={(e) => saveConfig({ ...config, theme: e.target.value as ThemeMode })}
            className="px-2.5 py-1 rounded-lg text-xs border border-[var(--claude-border)] bg-[var(--claude-surface)] text-[var(--claude-ink)]"
          >
            <option value="system">{s.themeSystem}</option>
            <option value="light">{s.themeLight}</option>
            <option value="dark">{s.themeDark}</option>
          </select>
        </div>
      </header>

      {/* Main Layout */}
      <div className="flex-1 max-w-5xl w-full mx-auto px-5 py-5 flex flex-col md:flex-row gap-5">
        <nav className="md:w-52 shrink-0 flex md:flex-col gap-1.5 overflow-x-auto">
          {(
            [
              { id: "install", label: s.navInstall, icon: InstallIcon },
              { id: "download", label: s.navDownload, icon: DownloadIcon },
              { id: "uninstall", label: s.navUninstall, icon: TrashIcon },
              { id: "logs", label: s.navLogs, icon: LogsIcon },
            ] as const
          ).map((item) => {
            const Icon = item.icon;
            const active = tab === item.id;
            return (
              <button
                key={item.id}
                type="button"
                onClick={() => {
                  setTab(item.id);
                  if (item.id === "uninstall") refreshInventory(lang);
                  if (item.id === "logs") refreshLogs();
                }}
                className={`flex items-center gap-2.5 px-3.5 py-2.5 rounded-xl text-xs font-medium whitespace-nowrap transition ${
                  active
                    ? "bg-[var(--claude-accent)] text-white shadow-xs"
                    : "text-[var(--claude-ink)] hover:bg-[var(--claude-surface-subtle)]"
                }`}
              >
                <Icon className="w-4 h-4" />
                <span>{item.label}</span>
              </button>
            );
          })}
        </nav>

        <main className="flex-1 min-w-0">
          {tab === "install" && (
            <InstallView
              bootstrap={bootstrap}
              lang={lang}
              selectedPkg={selectedPkg}
              detectError={detectError}
              selectedDrive={selectedDrive}
              onDriveChange={setSelectedDrive}
              onInspectPackage={handleInspectPackage}
              onInstall={handleInstall}
              busy={installBusy}
              steps={installSteps}
              installResult={installResult}
              installError={installError}
            />
          )}
          {tab === "download" && (
            <DownloadView
              defaultArch={bootstrap.host.arch}
              lang={lang}
              busy={downloadBusy}
              progress={downloadProgress}
              result={downloadResult}
              error={downloadError}
              onStartDownload={handleDownload}
              onCancelDownload={handleCancelDownload}
            />
          )}
          {tab === "uninstall" && (
            <UninstallView
              inventory={inventory}
              lang={lang}
              busy={uninstallBusy}
              steps={uninstallSteps}
              result={uninstallResult}
              error={uninstallError}
              onRefresh={() => refreshInventory(lang)}
              onUninstall={handleUninstall}
            />
          )}
          {tab === "logs" && (
            <LogsView
              lang={lang}
              host={bootstrap.host}
              logs={logs}
              selectedLogName={selectedLogName}
              selectedLogContent={selectedLogContent}
              onRefresh={refreshLogs}
              onSelectLog={handleSelectLog}
            />
          )}
        </main>
      </div>
    </div>
  );
}
export default App;
