import { useState } from "react";
import { t } from "../i18n";
import {
  formatBytes,
  type DownloadProgressEvent,
  type DownloadResult,
  type Language,
  type StructuredError,
} from "../types";

interface Props {
  defaultArch: string;
  lang: Language;
  busy: boolean;
  progress: DownloadProgressEvent | null;
  result: DownloadResult | null;
  error: StructuredError | null;
  onStartDownload: (arch: string, force: boolean) => Promise<void>;
  onCancelDownload: () => Promise<void>;
}

export function DownloadView({
  defaultArch,
  lang,
  busy,
  progress,
  result,
  error,
  onStartDownload,
  onCancelDownload,
}: Props) {
  const s = t(lang);
  const [arch, setArch] = useState(defaultArch === "arm64" ? "arm64" : "x64");
  const [force, setForce] = useState(false);

  const pct =
    progress && progress.total_bytes && progress.total_bytes > 0
      ? (progress.downloaded_bytes / progress.total_bytes) * 100
      : null;
  const etaSeconds =
    progress &&
    progress.total_bytes &&
    progress.total_bytes > progress.downloaded_bytes &&
    progress.speed_bytes_per_sec > 0
      ? Math.ceil((progress.total_bytes - progress.downloaded_bytes) / progress.speed_bytes_per_sec)
      : null;

  return (
    <div className="space-y-4">
      <section className="rounded-2xl border border-[var(--claude-border)] bg-[var(--claude-surface)] p-5 space-y-4">
        <div>
          <h2 className="text-base font-semibold">{s.downloadTitle}</h2>
          <p className="text-xs text-[var(--claude-muted)] mt-1">{s.downloadDesc}</p>
        </div>

        <div className="flex flex-wrap items-center gap-4">
          <div className="text-xs font-medium">{s.downloadArch}</div>
          <div className="inline-flex rounded-xl border border-[var(--claude-border)] p-1 bg-[var(--claude-surface-subtle)]">
            {(["x64", "arm64"] as const).map((item) => (
              <button
                key={item}
                type="button"
                disabled={busy}
                onClick={() => setArch(item)}
                className={`px-3 py-1 rounded-lg text-xs font-medium uppercase transition ${
                  arch === item
                    ? "bg-[var(--claude-surface)] text-[var(--claude-ink)] shadow-xs"
                    : "text-[var(--claude-muted)]"
                }`}
              >
                {item}
              </button>
            ))}
          </div>
        </div>

        <label className="flex items-center gap-2 text-xs cursor-pointer">
          <input
            type="checkbox"
            checked={force}
            disabled={busy}
            onChange={(e) => setForce(e.target.checked)}
            className="accent-[var(--claude-accent)]"
          />
          <span>{s.downloadForce}</span>
        </label>

        <div className="flex items-center gap-3">
          {!busy ? (
            <button
              type="button"
              onClick={() => onStartDownload(arch, force)}
              className="px-5 py-2.5 rounded-xl text-sm font-medium bg-[var(--claude-accent)] hover:bg-[var(--claude-accent-hover)] text-white transition"
            >
              {s.downloadBtn}
            </button>
          ) : (
            <button
              type="button"
              onClick={onCancelDownload}
              className="px-5 py-2.5 rounded-xl text-sm font-medium border border-red-500/40 text-red-600 dark:text-red-400 hover:bg-red-500/10 transition"
            >
              {s.downloadCancelBtn}
            </button>
          )}
        </div>
      </section>

      {progress && (
        <section className="rounded-2xl border border-[var(--claude-border)] bg-[var(--claude-surface)] p-4 space-y-2">
          <div className="flex justify-between text-xs">
            <span className="font-medium">
              {progress.file} {progress.version ? `(v${progress.version})` : ""}
            </span>
            <span className="font-mono text-[var(--claude-muted)]">
              {pct !== null ? `${pct.toFixed(1)}%` : progress.phase}
            </span>
          </div>
          <div className="h-2 rounded-full bg-[var(--claude-surface-subtle)] overflow-hidden">
            <div
              className="h-full bg-[var(--claude-accent)] transition-all duration-150"
              style={{
                width: `${Math.min(100, Math.max(progress.phase === "resolving" ? 12 : 0, pct ?? 0))}%`,
              }}
            />
          </div>
          <div className="flex justify-between text-[11px] font-mono text-[var(--claude-muted)]">
            <span>
              {formatBytes(progress.downloaded_bytes)}
              {progress.total_bytes ? ` / ${formatBytes(progress.total_bytes)}` : ""}
            </span>
            <span>
              {progress.speed_bytes_per_sec > 0
                ? `${formatBytes(progress.speed_bytes_per_sec)}/s`
                : ""}
              {etaSeconds !== null ? ` · ETA ${etaSeconds}s` : ""}
            </span>
          </div>
        </section>
      )}

      {result && (
        <section className="rounded-2xl border border-emerald-500/35 bg-emerald-500/10 p-4 text-xs space-y-1">
          <div className="font-semibold text-emerald-700 dark:text-emerald-300">
            {result.reused ? s.downloadReused : s.downloadSuccess}
          </div>
          <div className="font-mono">
            Claude v{result.version} ({result.arch}) — {formatBytes(result.size_bytes)}
          </div>
          <div className="font-mono text-[var(--claude-muted)] break-all">{result.msix_path}</div>
        </section>
      )}

      {error && (
        <section className="rounded-2xl border border-red-500/35 bg-red-500/10 p-4 text-xs space-y-1">
          <div className="font-semibold text-red-700 dark:text-red-300">
            [{error.code}] {error.message}
          </div>
          {error.hint && <div>{error.hint}</div>}
        </section>
      )}
    </div>
  );
}
