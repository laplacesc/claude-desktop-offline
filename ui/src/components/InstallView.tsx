import { useState } from "react";
import { open } from "@tauri-apps/plugin-dialog";
import { openPath } from "@tauri-apps/plugin-opener";
import { relationLabel, t } from "../i18n";
import {
  formatBytes,
  type AppBootstrap,
  type DeploymentStepEvent,
  type InspectedPackage,
  type InstallRequest,
  type InstallResult,
  type Language,
  type StructuredError,
} from "../types";
import { AlertIcon, ShieldCheckIcon } from "./Icons";

interface Props {
  bootstrap: AppBootstrap;
  lang: Language;
  selectedPkg: InspectedPackage | null;
  detectError: string | null;
  selectedDrive: string;
  onDriveChange: (drive: string) => void;
  onInspectPackage: (path: string) => Promise<void>;
  onInstall: (req: InstallRequest) => Promise<InstallResult>;
  busy: boolean;
  steps: DeploymentStepEvent[];
  installResult: InstallResult | null;
  installError: StructuredError | null;
}

export function InstallView({
  bootstrap,
  lang,
  selectedPkg,
  detectError,
  selectedDrive,
  onDriveChange,
  onInspectPackage,
  onInstall,
  busy,
  steps,
  installResult,
  installError,
}: Props) {
  const s = t(lang);
  const { host } = bootstrap;
  const [force, setForce] = useState(true);
  const [skipProvision, setSkipProvision] = useState(false);
  const [allowDowngrade, setAllowDowngrade] = useState(false);

  const pickFile = async () => {
    const file = await open({
      multiple: false,
      filters: [{ name: "MSIX Package", extensions: ["msix", "msixbundle"] }],
    });
    if (typeof file === "string") {
      await onInspectPackage(file);
    }
  };

  const fixedDrives = host.drives.filter((d) => d.is_fixed);
  const threeGiB = 3 * 1024 * 1024 * 1024;
  const isDowngradeBlocked = selectedPkg?.relation === "downgrade" && !allowDowngrade;
  const canInstall =
    !busy &&
    selectedPkg !== null &&
    selectedPkg.trusted &&
    !isDowngradeBlocked;

  return (
    <div className="space-y-4">
      {host.servicing_status.pending_reboot && (
        <div className="rounded-xl border border-amber-500/40 bg-amber-500/10 px-4 py-3 text-sm text-amber-800 dark:text-amber-300 flex items-start gap-2.5">
          <AlertIcon className="w-4 h-4 mt-0.5 shrink-0" />
          <div>{s.servicingPending}</div>
        </div>
      )}

      {/* Host summary */}
      <section className="rounded-2xl border border-[var(--claude-border)] bg-[var(--claude-surface)] p-4">
        <div className="flex items-center justify-between mb-3">
          <h2 className="text-sm font-semibold">{s.envTitle}</h2>
          <button
            type="button"
            onClick={() => openPath(host.portable_paths.pkg_dir)}
            className="text-xs px-2.5 py-1 rounded-lg border border-[var(--claude-border)] hover:bg-[var(--claude-surface-subtle)] transition"
          >
            {s.openPkgDir}
          </button>
        </div>
        <div className="grid grid-cols-2 sm:grid-cols-4 gap-3 text-xs">
          <div className="rounded-xl bg-[var(--claude-surface-subtle)] px-3 py-2">
            <div className="text-[var(--claude-muted)]">{s.osLabel}</div>
            <div className="font-medium mt-0.5 truncate">{host.os_caption} ({host.os_build})</div>
          </div>
          <div className="rounded-xl bg-[var(--claude-surface-subtle)] px-3 py-2">
            <div className="text-[var(--claude-muted)]">{s.archLabel}</div>
            <div className="font-medium mt-0.5 uppercase">{host.arch}</div>
          </div>
          <div className="rounded-xl bg-[var(--claude-surface-subtle)] px-3 py-2">
            <div className="text-[var(--claude-muted)]">{s.adminLabel}</div>
            <div className="font-medium mt-0.5">
              {host.is_elevated ? s.adminElevated : s.adminStandard}
            </div>
          </div>
          <div className="rounded-xl bg-[var(--claude-surface-subtle)] px-3 py-2">
            <div className="text-[var(--claude-muted)]">{s.sideloadLabel}</div>
            <div className="font-medium mt-0.5">
              {host.sideloading_enabled ? s.sideloadOn : s.sideloadOff}
            </div>
          </div>
        </div>
      </section>

      {/* Package Card */}
      <section className="rounded-2xl border border-[var(--claude-border)] bg-[var(--claude-surface)] p-4 space-y-3">
        <div className="flex items-center justify-between">
          <div>
            <h2 className="text-sm font-semibold">{s.pkgCardTitle}</h2>
            <p className="text-xs text-[var(--claude-muted)] mt-0.5">{s.pkgDropHint}</p>
          </div>
          <button
            type="button"
            disabled={busy}
            onClick={pickFile}
            className="px-3 py-1.5 rounded-lg text-xs font-medium border border-[var(--claude-border)] hover:bg-[var(--claude-surface-subtle)] disabled:opacity-50 transition"
          >
            {s.pkgPickBtn}
          </button>
        </div>

        {selectedPkg ? (
          <div className="rounded-xl border border-[var(--claude-border)] bg-[var(--claude-surface-subtle)] p-3.5 space-y-2.5">
            <div className="flex flex-wrap items-center justify-between gap-2">
              <div className="flex items-center gap-2 min-w-0">
                <span className="text-sm font-semibold truncate">
                  {selectedPkg.manifest.display_name || selectedPkg.manifest.name}
                </span>
                <span className="px-2 py-0.5 rounded-full text-[11px] font-medium bg-[var(--claude-accent)]/15 text-[var(--claude-accent)]">
                  {relationLabel(selectedPkg.relation, lang)}
                </span>
              </div>
              <div
                className={`flex items-center gap-1.5 text-xs font-medium ${
                  selectedPkg.trusted
                    ? "text-emerald-700 dark:text-emerald-400"
                    : "text-red-600 dark:text-red-400"
                }`}
              >
                {selectedPkg.trusted ? (
                  <ShieldCheckIcon className="w-4 h-4" />
                ) : (
                  <AlertIcon className="w-4 h-4" />
                )}
                <span>{selectedPkg.trusted ? s.pkgTrustValid : s.pkgTrustInvalid}</span>
              </div>
            </div>

            <div className="text-xs font-mono text-[var(--claude-muted)] break-all">
              {selectedPkg.path} ({formatBytes(selectedPkg.size_bytes)})
            </div>

            <div className="grid grid-cols-2 sm:grid-cols-3 gap-2 text-xs">
              <div>
                <span className="text-[var(--claude-muted)]">{s.pkgVersion}: </span>
                <span className="font-mono font-medium">
                  {selectedPkg.manifest.version} ({selectedPkg.manifest.architecture})
                </span>
              </div>
              <div>
                <span className="text-[var(--claude-muted)]">{s.pkgInstalled}: </span>
                <span className="font-mono font-medium">
                  {selectedPkg.installed_version ?? s.pkgNotInstalled}
                </span>
              </div>
              {selectedPkg.manifest.requires_service_elevation && (
                <div className="col-span-2 sm:col-span-1 text-[var(--claude-accent)] font-medium">
                  {s.pkgCoworkNote}
                </div>
              )}
            </div>

            {selectedPkg.trust_error && (
              <div className="text-xs text-red-600 dark:text-red-400 bg-red-500/10 rounded-lg px-3 py-2">
                {selectedPkg.trust_error}
              </div>
            )}
          </div>
        ) : (
          <div className="rounded-xl border border-dashed border-[var(--claude-border)] p-6 text-center text-xs text-[var(--claude-muted)]">
            {detectError ? `${s.pkgNone} — ${detectError}` : s.pkgNone}
          </div>
        )}
      </section>

      {/* Target Drive & Options */}
      <section className="rounded-2xl border border-[var(--claude-border)] bg-[var(--claude-surface)] p-4 space-y-4">
        <div>
          <h2 className="text-sm font-semibold mb-2">{s.driveTitle}</h2>
          <div className="grid grid-cols-1 sm:grid-cols-3 gap-2">
            {fixedDrives.map((d) => {
              const isNtfs = d.file_system.toUpperCase() === "NTFS";
              const hasSpace = d.free_bytes >= threeGiB;
              const disabled = !isNtfs || !hasSpace || busy;
              const active = selectedDrive.toUpperCase().startsWith(d.letter.toUpperCase());
              return (
                <button
                  key={d.root}
                  type="button"
                  disabled={disabled}
                  onClick={() => onDriveChange(d.root)}
                  className={`text-left rounded-xl border p-3 transition ${
                    active
                      ? "border-[var(--claude-accent)] bg-[var(--claude-accent)]/10"
                      : "border-[var(--claude-border)] hover:bg-[var(--claude-surface-subtle)]"
                  } disabled:opacity-50 disabled:cursor-not-allowed`}
                >
                  <div className="flex items-center justify-between text-xs font-semibold">
                    <span>
                      {d.root} {d.volume_name ? `(${d.volume_name})` : ""}
                    </span>
                    <span className="font-mono text-[11px] text-[var(--claude-muted)]">
                      {d.file_system}
                    </span>
                  </div>
                  <div className="text-xs text-[var(--claude-muted)] mt-1">
                    {formatBytes(d.free_bytes)} {s.driveFree} / {formatBytes(d.total_bytes)}
                  </div>
                  {!isNtfs && <div className="text-[11px] text-red-500 mt-0.5">{s.driveNonNtfs}</div>}
                  {isNtfs && !hasSpace && (
                    <div className="text-[11px] text-amber-600 mt-0.5">{s.driveLow}</div>
                  )}
                </button>
              );
            })}
          </div>
        </div>

        <div className="space-y-2 text-xs">
          <label className="flex items-center gap-2 cursor-pointer">
            <input
              type="checkbox"
              checked={force}
              onChange={(e) => setForce(e.target.checked)}
              className="accent-[var(--claude-accent)]"
            />
            <span>{s.optForce}</span>
          </label>
          <label className="flex items-center gap-2 cursor-pointer">
            <input
              type="checkbox"
              checked={skipProvision}
              onChange={(e) => setSkipProvision(e.target.checked)}
              className="accent-[var(--claude-accent)]"
            />
            <span>{s.optSkipProvision}</span>
          </label>
          {selectedPkg?.relation === "downgrade" && (
            <label className="flex items-center gap-2 cursor-pointer text-amber-700 dark:text-amber-300 font-medium">
              <input
                type="checkbox"
                checked={allowDowngrade}
                onChange={(e) => setAllowDowngrade(e.target.checked)}
                className="accent-[var(--claude-accent)]"
              />
              <span>{s.optAllowDowngrade}</span>
            </label>
          )}
        </div>

        <div className="flex justify-end">
          <button
            type="button"
            disabled={!canInstall}
            onClick={() =>
              onInstall({
                package_path: selectedPkg?.path ?? null,
                drive: selectedDrive || null,
                force,
                skip_provision: skipProvision,
                allow_downgrade: allowDowngrade,
                lang,
              })
            }
            className="px-5 py-2.5 rounded-xl text-sm font-medium bg-[var(--claude-accent)] hover:bg-[var(--claude-accent-hover)] text-white disabled:opacity-45 disabled:cursor-not-allowed transition"
          >
            {busy ? s.installingBtn : s.installBtn}
          </button>
        </div>
      </section>

      {/* Progress / Result / Error */}
      {(steps.length > 0 || installResult || installError) && (
        <section className="rounded-2xl border border-[var(--claude-border)] bg-[var(--claude-surface)] p-4 space-y-3">
          <h3 className="text-sm font-semibold">{s.installStepsTitle}</h3>
          <div className="space-y-1.5 max-h-48 overflow-y-auto text-xs font-mono">
            {steps.map((ev, i) => (
              <div key={i} className="flex items-center gap-2 text-[var(--claude-muted)]">
                <span className="px-1.5 py-0.5 rounded bg-[var(--claude-surface-subtle)] text-[11px]">
                  {ev.step}/{ev.total_steps}
                </span>
                <span className="text-[var(--claude-ink)]">{ev.message}</span>
              </div>
            ))}
          </div>

          {installResult && (
            <div className="rounded-xl border border-emerald-500/35 bg-emerald-500/10 p-3 text-xs space-y-1">
              <div className="font-semibold text-emerald-700 dark:text-emerald-300">
                {s.installSuccess} — Claude v{installResult.installed_version} ({installResult.action})
              </div>
              {installResult.install_location && (
                <div className="font-mono text-[var(--claude-muted)]">
                  {installResult.install_location}
                </div>
              )}
              {installResult.warning && (
                <div className="text-amber-700 dark:text-amber-300">{installResult.warning}</div>
              )}
            </div>
          )}

          {installError && (
            <div className="rounded-xl border border-red-500/35 bg-red-500/10 p-3 text-xs space-y-1">
              <div className="font-semibold text-red-700 dark:text-red-300">
                [{installError.code}] {installError.message}
              </div>
              {installError.hresult && (
                <div className="font-mono text-red-600 dark:text-red-400">
                  HRESULT: {installError.hresult}
                </div>
              )}
              {installError.hint && (
                <div className="text-[var(--claude-ink)]">{installError.hint}</div>
              )}
            </div>
          )}
        </section>
      )}
    </div>
  );
}
