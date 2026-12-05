import { useState } from "react";
import { openPath } from "@tauri-apps/plugin-opener";
import { t } from "../i18n";
import { formatBytes, type HostStatus, type Language, type LogFileEntry } from "../types";

interface Props {
  lang: Language;
  host: HostStatus;
  logs: LogFileEntry[];
  selectedLogName: string | null;
  selectedLogContent: string;
  onRefresh: () => Promise<void>;
  onSelectLog: (name: string) => Promise<void>;
}

export function LogsView({
  lang,
  host,
  logs,
  selectedLogName,
  selectedLogContent,
  onRefresh,
  onSelectLog,
}: Props) {
  const s = t(lang);
  const [copied, setCopied] = useState(false);

  const handleCopyDiagnostic = async () => {
    const installed = host.installed_packages
      .map((p) => `${p.full_name} v${p.version} (${p.install_location ?? "unknown"})`)
      .join("; ");
    const summary = [
      `OS: ${host.os_caption} (Build ${host.os_build}) [${host.arch}]`,
      `Elevated: ${host.is_elevated} | Sideloading: ${host.sideloading_enabled}`,
      `Portable: ${host.portable_paths.exe_dir} (read_only=${host.portable_paths.read_only_mode})`,
      `Installed MSIX: ${installed || "none"}`,
      `Provisioned: ${host.provisioned_present}`,
      `CoworkVMService: exists=${host.service_status.exists} state=${host.service_status.state} code=${host.service_status.query_code} orphan_reg=${host.service_status.orphan_registry_present}`,
      `Squirrel: installed=${host.squirrel_status.installed}`,
      `Pending Reboot: ${host.servicing_status.pending_reboot} (${host.servicing_status.reasons.join(", ")})`,
      selectedLogName ? `Active Log (${selectedLogName}):\n${selectedLogContent.slice(-4000)}` : "",
    ]
      .filter(Boolean)
      .join("\n");

    try {
      await navigator.clipboard.writeText(summary);
      setCopied(true);
      setTimeout(() => setCopied(false), 1800);
    } catch {
      // Clipboard API unavailable in headless/restricted context
    }
  };

  return (
    <div className="rounded-2xl border border-[var(--claude-border)] bg-[var(--claude-surface)] p-4 space-y-3">
      <div className="flex flex-wrap items-center justify-between gap-2">
        <h2 className="text-base font-semibold">{s.logsTitle}</h2>
        <div className="flex flex-wrap items-center gap-2">
          <button
            type="button"
            onClick={handleCopyDiagnostic}
            className="text-xs px-3 py-1.5 rounded-lg border border-[var(--claude-border)] hover:bg-[var(--claude-surface-subtle)] transition"
          >
            {copied ? s.logsCopiedDiag : s.logsCopyDiag}
          </button>
          <button
            type="button"
            onClick={() => openPath(host.portable_paths.pkg_dir)}
            className="text-xs px-3 py-1.5 rounded-lg border border-[var(--claude-border)] hover:bg-[var(--claude-surface-subtle)] transition"
          >
            {s.openPkgDir}
          </button>
          <button
            type="button"
            onClick={() => openPath(host.portable_paths.log_dir)}
            className="text-xs px-3 py-1.5 rounded-lg border border-[var(--claude-border)] hover:bg-[var(--claude-surface-subtle)] transition"
          >
            {s.logsOpenDir}
          </button>
          <button
            type="button"
            onClick={onRefresh}
            className="text-xs px-3 py-1.5 rounded-lg border border-[var(--claude-border)] hover:bg-[var(--claude-surface-subtle)] transition"
          >
            {s.logsRefresh}
          </button>
        </div>
      </div>

      <div className="grid grid-cols-1 md:grid-cols-3 gap-3 min-h-[380px]">
        <div className="rounded-xl border border-[var(--claude-border)] bg-[var(--claude-surface-subtle)] p-2 space-y-1 overflow-y-auto max-h-[420px]">
          {logs.length === 0 ? (
            <div className="p-4 text-center text-xs text-[var(--claude-muted)]">{s.logsEmpty}</div>
          ) : (
            logs.map((entry) => (
              <button
                key={entry.file_name}
                type="button"
                onClick={() => onSelectLog(entry.file_name)}
                className={`w-full text-left rounded-lg px-2.5 py-2 text-xs transition ${
                  selectedLogName === entry.file_name
                    ? "bg-[var(--claude-accent)] text-white"
                    : "hover:bg-[var(--claude-surface)]"
                }`}
              >
                <div className="font-mono truncate">{entry.file_name}</div>
                <div
                  className={`text-[11px] mt-0.5 ${
                    selectedLogName === entry.file_name ? "text-white/80" : "text-[var(--claude-muted)]"
                  }`}
                >
                  {formatBytes(entry.size_bytes)} · {new Date(entry.modified_epoch_secs * 1000).toLocaleString()}
                </div>
              </button>
            ))
          )}
        </div>

        <div className="md:col-span-2 rounded-xl border border-[var(--claude-border)] bg-[var(--claude-bg)] p-3 overflow-auto max-h-[420px]">
          {selectedLogName ? (
            <pre className="text-[11px] font-mono whitespace-pre-wrap break-all leading-relaxed">
              {selectedLogContent}
            </pre>
          ) : (
            <div className="h-full flex items-center justify-center text-xs text-[var(--claude-muted)]">
              {s.logsSelectHint}
            </div>
          )}
        </div>
      </div>
    </div>
  );
}
