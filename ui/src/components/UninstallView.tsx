import { useState } from "react";
import { t } from "../i18n";
import type {
  DeploymentStepEvent,
  Language,
  StructuredError,
  UninstallInventory,
  UninstallRequest,
  UninstallResult,
} from "../types";

interface Props {
  inventory: UninstallInventory | null;
  lang: Language;
  busy: boolean;
  steps: DeploymentStepEvent[];
  result: UninstallResult | null;
  error: StructuredError | null;
  onRefresh: () => Promise<void>;
  onUninstall: (req: UninstallRequest) => Promise<void>;
}

export function UninstallView({
  inventory,
  lang,
  busy,
  steps,
  result,
  error,
  onRefresh,
  onUninstall,
}: Props) {
  const s = t(lang);
  const [force, setForce] = useState(true);
  const [removeUserData, setRemoveUserData] = useState(false);
  const [removeCliConfig, setRemoveCliConfig] = useState(false);
  const [cleanEnvVars, setCleanEnvVars] = useState(false);

  return (
    <div className="space-y-4">
      <section className="rounded-2xl border border-[var(--claude-border)] bg-[var(--claude-surface)] p-5 space-y-4">
        <div className="flex items-start justify-between gap-3">
          <div>
            <h2 className="text-base font-semibold">{s.uninstallTitle}</h2>
            <p className="text-xs text-[var(--claude-muted)] mt-1">{s.uninstallDesc}</p>
          </div>
          <button
            type="button"
            disabled={busy}
            onClick={onRefresh}
            className="text-xs px-3 py-1.5 rounded-lg border border-[var(--claude-border)] hover:bg-[var(--claude-surface-subtle)] transition"
          >
            {s.logsRefresh}
          </button>
        </div>

        {inventory && (
          <div className="grid grid-cols-2 sm:grid-cols-5 gap-2.5 text-xs">
            <div className="rounded-xl bg-[var(--claude-surface-subtle)] p-3">
              <div className="text-[var(--claude-muted)]">{s.invMsix}</div>
              <div className="font-semibold mt-1">{inventory.installed_packages.length}</div>
            </div>
            <div className="rounded-xl bg-[var(--claude-surface-subtle)] p-3">
              <div className="text-[var(--claude-muted)]">{s.invProvisioned}</div>
              <div className="font-semibold mt-1">
                {inventory.provisioned_present ? s.invPresent : s.invAbsent}
              </div>
            </div>
            <div className="rounded-xl bg-[var(--claude-surface-subtle)] p-3">
              <div className="text-[var(--claude-muted)]">{s.invService}</div>
              <div className="font-semibold mt-1">
                {inventory.service_status.exists || inventory.service_status.orphan_registry_present
                  ? inventory.service_status.state
                  : s.invAbsent}
              </div>
            </div>
            <div className="rounded-xl bg-[var(--claude-surface-subtle)] p-3">
              <div className="text-[var(--claude-muted)]">{s.invSquirrel}</div>
              <div className="font-semibold mt-1">
                {inventory.squirrel_status.installed ? s.invPresent : s.invAbsent}
              </div>
            </div>
            <div className="rounded-xl bg-[var(--claude-surface-subtle)] p-3">
              <div className="text-[var(--claude-muted)]">{s.invProcesses}</div>
              <div className="font-semibold mt-1">{inventory.running_owned_pids.length}</div>
            </div>
          </div>
        )}

        <div className="space-y-2.5 text-xs">
          <label className="flex items-center gap-2 cursor-pointer">
            <input
              type="checkbox"
              checked={force}
              onChange={(e) => setForce(e.target.checked)}
              className="accent-[var(--claude-accent)]"
            />
            <span>{s.optForceKill}</span>
          </label>
          <label className="flex items-center gap-2 cursor-pointer">
            <input
              type="checkbox"
              checked={removeUserData}
              onChange={(e) => setRemoveUserData(e.target.checked)}
              className="accent-[var(--claude-accent)]"
            />
            <span>{s.optUserData}</span>
          </label>
          <label className="flex items-center gap-2 cursor-pointer text-amber-700 dark:text-amber-300">
            <input
              type="checkbox"
              checked={removeCliConfig}
              onChange={(e) => setRemoveCliConfig(e.target.checked)}
              className="accent-[var(--claude-accent)]"
            />
            <span>{s.optCliConfig}</span>
          </label>
          <label className="flex items-center gap-2 cursor-pointer">
            <input
              type="checkbox"
              checked={cleanEnvVars}
              onChange={(e) => setCleanEnvVars(e.target.checked)}
              className="accent-[var(--claude-accent)]"
            />
            <span>
              {s.optEnvVars}
              {inventory && inventory.detected_env_vars.length > 0
                ? ` (${inventory.detected_env_vars.join(", ")})`
                : ""}
            </span>
          </label>
        </div>

        <div className="rounded-xl bg-[var(--claude-surface-subtle)] px-3 py-2 text-[11px] text-[var(--claude-muted)]">
          {s.firewallNote}
        </div>

        <div className="flex justify-end">
          <button
            type="button"
            disabled={busy}
            onClick={() =>
              onUninstall({
                force,
                remove_user_data: removeUserData,
                remove_cli_config: removeCliConfig,
                clean_env_vars: cleanEnvVars,
                clean_firewall: false,
                lang,
              })
            }
            className="px-5 py-2.5 rounded-xl text-sm font-medium bg-red-600 hover:bg-red-700 text-white disabled:opacity-50 transition"
          >
            {busy ? s.uninstallingBtn : s.uninstallBtn}
          </button>
        </div>
      </section>

      {(steps.length > 0 || result || error) && (
        <section className="rounded-2xl border border-[var(--claude-border)] bg-[var(--claude-surface)] p-4 space-y-3">
          <div className="space-y-1.5 max-h-40 overflow-y-auto text-xs font-mono">
            {steps.map((ev, i) => (
              <div key={i} className="text-[var(--claude-muted)]">
                [{ev.step}/{ev.total_steps}] {ev.message}
              </div>
            ))}
          </div>

          {result && (
            <div className="rounded-xl border border-emerald-500/35 bg-emerald-500/10 p-3 text-xs space-y-1">
              <div className="font-semibold text-emerald-700 dark:text-emerald-300">
                {s.uninstallSuccess}
              </div>
              <div>
                MSIX: {result.removed_packages.length} · Provisioned:{" "}
                {String(result.removed_provisioned)} · Squirrel: {String(result.removed_squirrel)} ·
                Service absent: {String(result.service_absent_verified)}
              </div>
              <div className="text-[var(--claude-muted)]">{result.appx_data_warning}</div>
            </div>
          )}

          {error && (
            <div className="rounded-xl border border-red-500/35 bg-red-500/10 p-3 text-xs space-y-1">
              <div className="font-semibold text-red-700 dark:text-red-300">
                [{error.code}] {error.message}
              </div>
              {error.hint && <div>{error.hint}</div>}
            </div>
          )}
        </section>
      )}
    </div>
  );
}
